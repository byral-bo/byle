# Arquitectura de Byle

Esta página separa la arquitectura implementada de las direcciones de diseño.
No afirma que las capas experimentales o propuestas estén listas para uso.

## Implementación actual

Byle es un compilador y runtime escritos principalmente en Rust. El compilador
transforma archivos `.by` mediante lexer/parser, HIR, análisis semántico, MIR,
análisis de ownership, backend LLVM y linker. El CLI `by` coordina las
operaciones que se ofrecen a los usuarios. El runtime nativo y el runtime WASM
son implementaciones distintas; la cobertura de uno no demuestra paridad con
el otro.

El detalle de crates y el flujo real están en la
[arquitectura actual del compilador](../06-compiler/architecture-current.md).
La guía del repositorio resume los comandos y límites conocidos en
[`AGENTS.md`](../../AGENTS.md). La sintaxis y sus garantías verificadas se
describen en la [referencia del lenguaje](../15-byle-syntax-reference.md) y la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

## Principios de evolución

- Mantener límites claros entre frontend, semántica, MIR, backend, runtime,
  plataforma y herramientas; una regla debe tener una capa propietaria.
- Diseñar Byle con identidad propia. La legibilidad puede inspirarse en
  lenguajes de alto nivel y el control de recursos en lenguajes de sistemas,
  pero una semejanza sintáctica no implica igual semántica ni garantías.
- Evaluar cada cambio por claridad de lectura, consistencia, coste de
  implementación, diagnósticos, seguridad de memoria, ABI y evolución futura.
- Para cambios incompatibles o decisiones semánticas de largo alcance, escribir
  una propuesta/RFC antes de implementar; registrar la decisión y sus efectos
  de migración. No congelar una sintaxis solo porque ya existe si la evidencia
  muestra que es ambigua o difícil de evolucionar.
- Actualizar referencia, pruebas positivas y negativas, y matriz de evidencia
  junto con el cambio de implementación.

## Ecosistema y propuestas

UI, gráficos, ventanas, aplicaciones y soporte de plataformas adicionales son
áreas separadas del compilador central. Su presencia en documentación o en un
crate experimental no demuestra que estén listas para producción. Las
decisiones de arquitectura de plataforma se registran en
[`ADR-0001`](../10-design/adr/0001-layered-architecture.md); las RFC y los
roadmaps son propuestas o dirección, no evidencia de funciones publicadas.
