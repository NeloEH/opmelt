<?php
/* visitas.php: una pagina con un bucle de 1500 vueltas seguidas, que compensa convertir, y otro de 3, que no. Entre los dos hay otro trabajo. */
function largo(array $a, int $n): int { $s = 7; for ($i = 0; $i < $n; $i++) $s = ($s * 31 + $a[$i & 7]) & 0xffffff; return $s; }
function corto(array $a): int { $s = 0; foreach ($a as $x) $s += $x & 7; return $s; }
$x = strlen(serialize(range(1, 20000))); echo largo(range(1, 8), 1500), ' ', corto([1, 9, 4]), ' ', $x, "\n";
