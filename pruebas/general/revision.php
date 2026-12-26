<?php
// revision.php: fallos que encontraron las revisiones de la version en registros. Cada uno daba otro resultado, o tumbaba PHP, antes de arreglarlo.
// 1. Una propiedad estatica como argumento de una funcion que aun no se conoce al compilar.
class P { public static $n = 5; function res($a, $b) { return $a - $b; } function v($n) { $s = 0; for ($i = 0; $i < $n; $i++) $s += $this->res($i, self::$n); return $s; } }
echo (new P)->v(9), "\n", (new P)->v(9), "\n";
function antes($n) { $s = 0; for ($i = 0; $i < $n; $i++) $s += luego($i, P::$n); return $s; }
if (P::$n) { function luego($a, $b) { return $a * $b; } }
echo antes(9), ' ', antes(9), "\n";
// 2. Un metodo que no es estatico, llamado como si lo fuera, lanza Error todas las veces.
class A { function doble($x) { return $x * 2; } static function dentro($x) { return self::doble($x) + 1; } }
function mal($n) { $s = 0; for ($i = 0; $i < $n; $i++) try { $s += A::doble($i); } catch (Error $e) { $s += 1000; } return $s; }
function peor($n) { $s = 0; for ($i = 0; $i < $n; $i++) try { $s += A::dentro($i); } catch (Error $e) { $s += 1000; } return $s; }
echo mal(6), ' ', mal(6), ' ', peor(6), ' ', peor(6), "\n";
// 3. empty() de una propiedad que vale NAN avisa, y el aviso puede cambiar variables o lanzar.
class S { public static $x = 1.5; public $y = 1.5; }
set_error_handler(function ($n, $m, $f, $l) { $GLOBALS['t'] += 1000; echo "[$l $m]"; return true; });
$t = 0; for ($i = 0; $i < 8; $i++) { $t += $i * 2; if (empty(S::$x)) $t += 5; $t += 1; if ($i == 3) S::$x = NAN; } echo $t, "\n";
$t = 0; $o = new S; for ($i = 0; $i < 8; $i++) { $t += $i * 2; if (empty($o->y)) $t += 5; $t += 1; if ($i == 3) $o->y = NAN; } echo $t, "\n";
set_error_handler(function ($n, $m) { throw new Exception($m); });
function lanza($n) { $s = 0; for ($i = 0; $i < $n; $i++) { try { if (empty(S::$x)) $s += 5; $s += $i; } catch (Exception $e) { $s += 100; } } return $s; } echo lanza(6), ' ', lanza(6), "\n"; restore_error_handler(); restore_error_handler();
// 4. Dos metodos con el mismo cuerpo y distinto tipo de lo que devuelven.
class M1 { static function m($x): int { return $x / 2; } } class M2 { static function m($x): int|float { return $x / 2; } } class M3 { static function s($x) { return M1::m($x) + M2::m($x) * 100; } }
set_error_handler(function ($n, $m) { static $k = 0; if ($k++ < 3) echo "[$m]"; return true; });
for ($j = 0; $j < 4; $j++) { $s = 0; for ($i = 0; $i < 9; $i++) $s += M3::s($i); echo $s, ' '; } echo M3::s(3), ' ', M3::s(3), "\n";
