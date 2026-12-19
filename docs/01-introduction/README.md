# 01-introduction

> Introducción al lenguaje de programación Byle.

## Files

| Document | Description |
|----------|-------------|
| `vision.md` | Visión, objetivos y público previsto |
| `philosophy.md` | Legibilidad, control y límites del lenguaje |
| `principles.md` | Decisiones de diseño y estado comprobado |
| `architecture.md` | Arquitectura por capas del ecosistema |
| `roadmap.md` | Roadmap histórico; no acredita estado de release |
| `faq.md` | Preguntas frecuentes |

## Resumen

Byle es un lenguaje compilado con sintaxis concisa, inferencia estática,
binding mutable marcado con `^`, opcionales `T?`, errores `T!` y acceso a
punteros/FFI. El análisis de ownership y borrowing es parcial; `null` existe
para punteros raw y no debe confundirse con `none`. La referencia principal y
la matriz de pruebas documentan el alcance real, las limitaciones y el estado
de la biblioteca estándar.
