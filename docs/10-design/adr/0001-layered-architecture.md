# ADR-0001: Arquitectura por capas para la plataforma

**Estado:** Aceptado como dirección de diseño; implementación parcial
**Fecha:** 2026-07-03

Este ADR registra una intención arquitectónica. No certifica que todas las
capas estén implementadas ni que cada crate dependa exclusivamente de la capa
inmediatamente inferior. El estado concreto del compilador está en
[`architecture-current.md`](../../06-compiler/architecture-current.md).

## Contexto

Byle necesita límites explícitos entre el lenguaje, el runtime, las APIs de
plataforma y las herramientas para que puedan evolucionar sin mezclar
responsabilidades. La propuesta original también contempla una plataforma de
UI y gráficos, que sigue siendo una dirección futura.

## Decisión

Usar una arquitectura por capas con dependencias que fluyen hacia servicios de
nivel inferior mediante interfaces explícitas. No se exige que cada componente
use solo la capa inmediatamente inferior: las dependencias reales se
determinan por las responsabilidades de los crates y sus APIs.

```text
Aplicaciones
UI
Escena y gráficos
Ventanas
Plataforma
Runtime
Lenguaje y compilador
```

El package manager es una herramienta transversal. Su alcance implementado se
define en la documentación de herramientas y paquetes.

## Consecuencias

**Positivas:**

- Los límites ayudan a revisar y cambiar subsistemas de forma localizada.
- Las APIs de plataforma pueden aislar diferencias de sistema operativo.
- El compilador puede mantenerse separado de UI, ventanas y gráficos.

**Costes y límites:**

- Las abstracciones añaden mantenimiento y deben justificarse por uso real.
- La portabilidad depende de implementar y probar cada target; la arquitectura
  por sí sola no la garantiza.
- Las capas propuestas no deben presentarse como APIs disponibles hasta que
  exista implementación y evidencia de pruebas.
