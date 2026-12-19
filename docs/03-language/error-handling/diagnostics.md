# Diagnostics

El compilador reporta errores con código, mensaje y ubicación en el archivo
fuente. Los códigos implementados están definidos en
`crates/byc_core/src/diagnostic.rs`; esta tabla resume los códigos actuales.

## Formato de error

La ubicación incluye el nombre, línea y columna del archivo. Las posiciones
de diagnósticos sobre código de usuario se mantienen relativas al archivo, aun
cuando el compilador antepone su prelude interno.

## Codis de error

| Código | Significado |
|---|---|
| `BYLE-E0001` | Type mismatch |
| `BYLE-E0002` | Unhandled error value |
| `BYLE-E0003` | Unsafe operation outside unsafe block |
| `BYLE-E0004` | Non-exhaustive match |
| `BYLE-E0005` | Unreachable code |
| `BYLE-E0006` | Circular dependency detected |
| `BYLE-E0007` | Cannot modify constant |
| `BYLE-E0008` | Optional value not checked |
| `BYLE-E0009` | Undefined symbol |
| `BYLE-E0010` | Potential data loss |
| `BYLE-E0011` | Integer overflow |
| `BYLE-E0012` | Division by zero |
| `BYLE-E0013` | Invalid UTF-8 sequence |
| `BYLE-E0014` | Cannot access private member |
| `BYLE-E0015` | Unused import |
| `BYLE-E0016` | Dead code |
| `BYLE-E0017` | Unknown generic type |
| `BYLE-E0018` | Fallible function not handled |
| `BYLE-E0019` | Cannot inherit from final class |
| `BYLE-E0020` | Invalid attribute argument |
| `BYLE-E0021` | Unsupported async function signature (currently more than one parameter) |
| `BYLE-E0022` | Contract method implementation is not public |

## Warnings

| Código | Condición |
|---|---|
| `BYLE-W0001` | Unused variable |
| `BYLE-W0002` | Shadowed variable |
| `BYLE-W0003` | Redundant cast |

## See also

- [`../syntax/error-propagation.md`](../syntax/error-propagation.md) — propagación de errores Byle
- [`../../06-compiler/diagnostics.md`](../../06-compiler/diagnostics.md) — implementación de diagnósticos
- [`../../06-compiler/borrow-analysis.md`](../../06-compiler/borrow-analysis.md) — análisis de ownership
