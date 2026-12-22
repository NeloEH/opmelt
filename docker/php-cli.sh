#!/bin/bash
# n <archivo>: ejecuta con la extension; variables NATIVO_GRABA / NATIVO_LIB
exec php -d zend_extension=/obra/ext/modules/opmelt.so -d opcache.enable_cli=1 -d opcache.jit=disable -d opcache.file_update_protection=0 -d opcache.interned_strings_buffer=32 -d opcache.memory_consumption=512 -d opcache.max_accelerated_files=60000 -d opcache.validate_timestamps=1 -d memory_limit=1G "$@"
