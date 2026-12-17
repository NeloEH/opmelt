PHP_ARG_ENABLE([nativo],[si activar nativo],[AS_HELP_STRING([--enable-nativo],[codigo PHP recompilado])],[yes])
PHP_NEW_EXTENSION(nativo, nativo.c, $ext_shared,, -O2 -Wall, , yes)
