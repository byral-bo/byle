# Self-hosting: estado y criterios

## Estado actual

Byle **no es self-hosted**. El compilador `by` y el runtime nativo se
implementan en Rust dentro de este repositorio. `by` compila programas Byle; no
compila su propio código fuente ni se construye desde una implementación Byle
del compilador.

Que Byle pueda declarar `extern fn`, enlazar bibliotecas nativas o ejecutar
subprocesos permite integrar código externo. Eso no convierte una biblioteca
Rust en código Byle ni demuestra que el runtime, el parser, el analizador
semántico, MIR, el backend o el CLI se puedan portar sin trabajo adicional.
Los ejemplos e inventarios de planes anteriores que afirmaban lo contrario no
son una especificación del lenguaje ni evidencia de implementación.

El alcance funcional del lenguaje y sus límites comprobados se mantienen en la
[matriz de conformidad](../tests/SYNTAX_CHECKLIST.md). Los comandos soportados
para construir y ejecutar Byle están en [BUILD.md](../BUILD.md); el estado de
distribución está en la [guía de releases](11-project/release.md).

## Qué significa self-hosting

El compilador está escrito en Byle y una cadena bootstrap reproducible permite
construirlo desde fuentes limpias. Para demostrarlo, el proyecto deberá:

1. Tener en Byle una implementación funcional del compilador y de las
   herramientas necesarias para construirlo.
2. Construir el compilador Byle con una versión previamente disponible.
3. Reconstruirlo usando el compilador recién generado y comparar los
   artefactos o verificar su comportamiento de forma reproducible.
4. Probar esa cadena en los sistemas y arquitecturas que se anuncien como
   soportados.

No se ha completado ninguno de esos pasos como una cadena bootstrap del
compilador; por tanto, no se debe describir Byle como self-hosted.

## Posible trabajo futuro

Un proyecto de self-hosting requerirá una propuesta separada que divida el
compilador por etapas, mida las dependencias de cada etapa y defina una
bootstrap reproducible. Antes de iniciarlo, el lenguaje necesitará contratos
estables para las áreas que use el compilador, especialmente manejo de errores,
colecciones, módulos, FFI, memoria y ejecución de herramientas. La priorización
debe basarse en las carencias comprobadas en la matriz de conformidad y no en
los porcentajes o estimaciones de los planes históricos.
