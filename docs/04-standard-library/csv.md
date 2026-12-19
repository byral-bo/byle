# `std.csv`

El wrapper actual expone la clase estática `Csv` y representa resultados de
parseo como handles `i64`. No ofrece objetos `csv.row`, conversión genérica a
clases ni errores `T!` según los archivos fuente actuales.

```by
table = Csv.parse("name,age\nByle,30\n")
rows = Csv.row_count(table)
columns = Csv.col_count(table)
name = Csv.get_col(table, "name", 0)
serialized = Csv.to_str(table)
Csv.free(table)
```

## API declarada por `std/csv.by`

| Método | Firma aproximada del wrapper |
|---|---|
| `Csv.parse(data)` | `&str -> i64` |
| `Csv.parse_delim(data, delimiter)` | `(&str, &str) -> i64` |
| `Csv.parse_file(path)` | `&str -> i64` (retorna cero si no encuentra/lee archivo) |
| `Csv.free(handle)` | `i64 -> void` |
| `Csv.row_count(handle)` | `i64 -> i32` |
| `Csv.col_count(handle)` | `i64 -> i32` |
| `Csv.get(handle, row, col)` | `(i64, i32, i32) -> str` |
| `Csv.get_col(handle, column, row)` | `(i64, &str, i32) -> str` |
| `Csv.to_str(handle)` | `i64 -> str` |
| `Csv.to_file(path, handle)` | `(&str, i64) -> bool` — false si falla la escritura |

`parse_file` lee el archivo mediante funciones de filesystem y usa delimitador
coma. El runtime entiende delimitadores configurables de un carácter, comillas,
comillas escapadas (`""`), CRLF y saltos de línea dentro de campos; al
serializar vuelve a escapar los campos cuando hace falta. El E2E y las pruebas
Rust cubren esos casos y rechazan comillas sin cerrar, texto tras la comilla
de cierre y filas con distinto número de columnas. Los campos vacíos finales
se conservan. Aún faltan casos de encoding y validación más amplia de formatos;
la suite está en `tests/std_csv.by`.
