# SuperWallpaper

Reparte **una sola imagen** entre monitores de distinta resolución (por ejemplo 1080p + 4K del mismo tamaño físico) y te deja **alinearla visualmente**. Pensado para Windows 10/11.

- Trabaja en **milímetros reales**: cada monitor muestra la zona física que le corresponde, a su resolución nativa.
- **Altura por monitor** (soportes a distinta altura), **marcos** entre pantallas, zoom y desplazamiento.
- Vista previa en la ventana con la imagen ya partida; ajustas y ves el resultado antes de aplicar.
- **Nada en segundo plano**: genera un PNG, se lo entrega a Windows (modo *Abarcar*) y el programa termina. El fondo se queda aunque el programa esté cerrado.
- Un solo `.exe`, sin instalador, sin dependencias de Python.

## Uso

1. Abre `superwallpaper.exe`.
2. Arrastra una imagen a la ventana (o escribe su ruta y pulsa Cargar).
3. Revisa los monitores detectados; pon las **pulgadas** reales de cada uno.
4. Ajusta la **Altura** (▲▼ o arrastrando el número) hasta que el horizonte coincida entre pantallas.
5. **Aplicar y cerrar**.

Cuando igualen las alturas, pon Altura en 0 y vuelve a aplicar.

Línea de comandos (sin ventana):

```
superwallpaper --apply             aplica los ajustes guardados y sale
superwallpaper --out salida.png    solo genera el PNG
```

Los ajustes se guardan en `%LOCALAPPDATA%\SuperWallpaper\config.txt`.

## Notas

- Supone los monitores en **una fila**, ordenados por su posición X en Configuración > Pantalla.
- La posición Y de Windows solo se usa para el lienzo; la altura física es la que pones en "Altura".
- Memoria: la imagen se decodifica solo al aplicar y se libera; la ventana usa una miniatura de 1600 px.
- La detección de monitores y el cambio de fondo usan la API de Windows y están sin probar en un equipo real al escribir esto; las pruebas automáticas cubren la geometría y el render.

## Compilar

```
cargo test
cargo build --release     # target/release/superwallpaper.exe
```

Licencia MIT.
