# `std.cli`

Wrapper de argumentos de línea de comandos. La API está expuesta como métodos
estáticos de `Cli`, no como el objeto dictado por ejemplos previos.

```by
Cli.define("name", "n", "name", "world")
Cli.parse()
name = Cli.get("name")
verbose = Cli.has("verbose")
```

## API del wrapper

| Método | Retorno |
|---|---|
| `Cli.parse()` | `void` (inicializa el estado global del parser) |
| `Cli.arg(index: i32)` | `str` |
| `Cli.argc()` | `i32` |
| `Cli.has(name: &str)` | `bool` |
| `Cli.get(name: &str)` | `str` |
| `Cli.get_int(name: &str)` | `i64` |
| `Cli.get_bool(name: &str)` | `bool` |
| `Cli.define(name, short, description, default)` | `void` |
| `Cli.help()` | `str` |

`Cli.parse()` no devuelve un handle: inicializa el estado global que consultan
`argc`, `arg`, `has` y `get*`; no existe una API `args["name"]`. El parser acepta `--name=value` y
`--name value`. Las definiciones cuyo default es exactamente `true` o `false`
se tratan como flags booleanas: `--verbose` las activa sin consumir el
argumento posicional siguiente; para asignar explícitamente `false`, usa
`--verbose=false`. Si falta el valor de una opción no booleana, se conserva el
default declarado. Los números negativos son valores separados válidos.
El marcador `--` termina el parsing de opciones; los argumentos restantes se
conservan como posicionales incluso si empiezan con guion.
`get_bool` acepta `1/0`, `true/false`, `yes/no` y `on/off` (sin distinguir
mayúsculas); cualquier otro valor se interpreta como `false`. Los índices
posicionales negativos o fuera de rango producen `""`.

El E2E [`tests/std_cli.by`](../../tests/std_cli.by) comprueba flags con valor,
flags booleanos, argumentos posicionales y ayuda; el runner lo invoca con
`--port 9000 -v in.txt`. También comprueba que un flag omitido no
aparezca en `has`, que `get` devuelva vacío y que `get_int` use el default
declarado. La suite trata cualquier salida `FAIL:` como fallo, incluso si el
proceso termina con código cero. Tests Rust cubren también `--port=9001`,
valores negativos, flags cortas y opciones sin valor. La conversión numérica
inválida aún requiere un caso dedicado.
