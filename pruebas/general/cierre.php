<?php
/* Un bucle al final de un archivo: sus variables siguen vivas cuando termina (las lee una funcion de cierre o quien lo incluyo). */
if (isset($dentro)) { $x = 0; for ($i = 0; $i < 5; $i++) $x += $i * $dentro; return; }
register_shutdown_function(function () { var_dump($GLOBALS['x'], $GLOBALS['i'], $GLOBALS['d']); });
function incluye($dentro) { include __FILE__; return [$x, $i]; }
echo json_encode([incluye(1), incluye(2.5), incluye(PHP_INT_MAX)]), "\n";
$x = 0; $d = 0.5; for ($i = 0; $i < 9; $i++) { $x++; $d *= 1.5; }
