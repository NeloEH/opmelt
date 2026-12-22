<?php
// Solo para medir: deserializa K veces los datos guardados en las caches de Drupal (/obra/unser.hex, una entrada en hexadecimal por linea) y devuelve
// los nanosegundos del bucle, sin contar la lectura del archivo. Sirve para ver el coste de unserialize() con OPcache caliente, dentro de PHP-FPM.
$k = (int) ($_GET['k'] ?? 5); $d = array_map('hex2bin', file('/obra/unser.hex', FILE_IGNORE_NEW_LINES));
$t = hrtime(true); $n = 0;
for ($i = 0; $i < $k; $i++) foreach ($d as $s) { $v = unserialize($s, ['allowed_classes' => false]); $n += is_array($v) ? count($v) : 1; }
echo hrtime(true) - $t, ' ', count($d), ' ', $n, ' ', md5(serialize(array_map(fn($s) => unserialize($s, ['allowed_classes' => false]), $d)));
