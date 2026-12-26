# Paletas fijas de Twili

Estos 29 archivos (`<familia>/<variante>/<modo>.txt`) se copiaron sin modificar
de las paletas de Caelestia:

`Reference/twili-shell-refs/cli/src/caelestia/data/schemes/`

Se incluyen en el binario con `include_str!` y se leen en tiempo de compilación;
`twili` nunca lee `Reference/` al ejecutarse.

## Licencia

Caelestia y Twili se distribuyen bajo **GPL-3.0**. Consulta el archivo `LICENSE`
en la raíz de este repositorio.
