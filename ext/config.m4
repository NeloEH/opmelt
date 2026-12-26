PHP_ARG_ENABLE([opmelt],[si activar opmelt],[AS_HELP_STRING([--enable-opmelt],[codigo PHP recompilado])],[yes])
PHP_NEW_EXTENSION(opmelt, nativo.c muestra.c llamadas.c detecta.c, $ext_shared,, -O2 -Wall, , yes)
