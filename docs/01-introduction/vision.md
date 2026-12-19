# Visión

Byle es un lenguaje compilado y estáticamente tipado, diseñado para sistemas,
herramientas CLI y desarrollo de aplicaciones. La legibilidad, el rendimiento
nativo y la seguridad de memoria son objetivos; no representan garantías
uniformes del estado actual. Para lo implementado y probado, consulta la
[referencia del lenguaje](../15-byle-syntax-reference.md) y la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

## Objetivos

| Aspecto | Objetivo | Referencia |
|---------|----------|------------|
| Velocidad de compilación | Objetivo: iteración rápida | Medir con benchmarks reproducibles por host. |
| Rendimiento | Código nativo | No prometer paridad con C/Rust sin benchmark comparable y reproducible. |
| Legibilidad | Inspirada en Python | Indentación, sin llaves ni punto y coma obligatorios. |
| Seguridad de memoria | Objetivo | El análisis Move/borrow actual es parcial; `null` existe para `ptr`. |
| Tipado estático | Objetivo | Hay inferencia y validación semántica; las coerciones dependen del contexto. |

## Audiencia

Byle está pensado para:

- **Desarrolladores backend** — APIs, microservicios y CLIs.
- **Equipos** que valoran legibilidad y rendimiento.
- **Proyectos** que necesitan código nativo con una sintaxis concisa.
- **Desarrolladores de Rust, Python o Go** que buscan explorar otro equilibrio
  entre control, sintaxis y tooling; no se promete equivalencia de seguridad ni
  rendimiento con esos lenguajes.

## Inspiración

> «Rendimiento nativo con sintaxis legible y control explícito.»

No pretende ser un clon de otro lenguaje. Sus influencias son objetivos de
diseño:

- **C:** compilación nativa y control de bajo nivel.
- **Rust:** ideas de ownership y borrowing, todavía con garantías parciales.
- **Go:** simplicidad y tooling integrado.
- **Python:** legibilidad e indentación.

## See also

- `philosophy.md` — Principios de legibilidad, control y límites actuales.
- `principles.md` — Decisiones y estado comprobado del diseño.
- `architecture.md` — Arquitectura del ecosistema
