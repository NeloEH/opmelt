<?php
/* mide_caso.php: lo que comparten ajenos.php y examen.php. Ejecuta un caso de $casos: el resultado a la salida; el minimo y la mediana de CPU (ms) a stderr. */
$f = $casos[$argv[1] ?? ''] ?? null; if (!$f) { echo implode(' ', array_keys($casos)), "\n"; exit; }
$cpu = function () { $r = getrusage(); return $r['ru_utime.tv_sec'] * 1e3 + $r['ru_utime.tv_usec'] / 1e3; }; $ms = []; $r0 = null;
for ($v = (int) ($argv[2] ?? 7); $v > 0; $v--) { $t = $cpu(); $r = $f(); $ms[] = $cpu() - $t; if ($r0 !== null && $r !== $r0) { echo "CAMBIA ENTRE VUELTAS\n"; exit(1); } $r0 = $r; }
sort($ms); echo $argv[1], ' ', json_encode($r0), "\n"; fprintf(STDERR, "%s %.2f %.2f\n", $argv[1], $ms[0], $ms[intdiv(count($ms), 2)]);
