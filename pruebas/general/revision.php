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
restore_error_handler();
// 5. Dos bucles que se solapan (continue 2) y solo uno pasa a nativo.
function solapa($v) { $s = 0; $i = 0;
	while (true) { $i++; $s += $i * 3; $s ^= $i; $s &= 0xffffff;
		foreach ($v as $y) { if ($y === 0 && $i < 50) continue 2;
			$s += crc32("a$y") & 7; $s += crc32("b$y") & 7; $s += crc32("c$y") & 7; $s += crc32("d$y") & 7; $s += crc32("e$y") & 7; $s += crc32("f$y") & 7; $s += crc32("g$y") & 7; $s += crc32("h$y") & 7; }
		return $s; } }
function solapa2($v) { $s = 0; $i = 0; while (true) { $i++; $s += crc32("a$i") & 7; $s += crc32("b$i") & 7; $s += crc32("c$i") & 7; $s += crc32("d$i") & 7; $s += crc32("e$i") & 7; $s += crc32("f$i") & 7; foreach ($v as $y) { if ($y === 40 && $i < 50) continue 2; $s += $y * 3; $s ^= $i; $s &= 0xffffff; $s += $y % 7; $s -= $i; $s |= 1; } return $s; } }
$v = range(0, 9000); for ($k = 0; $k < 9; $k++) $r = solapa($v) . ' ' . solapa2($v); echo $r, "\n";
// 6. Un valor prestado y la tabla de la que sale: PHP la copia antes de escribir en ella.
class Hist { public array $e = []; function f($n) { $t = 0; for ($i = 0; $i < $n; $i++) { $this->e = ['v' => $i, 'h' => [$i]]; $this->e['h'][] = $this->e; $t += count($this->e['h'][1]['h']); } return $t; }
	function g($n) { $t = 0; for ($i = 0; $i < $n; $i++) { $this->e = ['v' => $i, 'h' => [$i]]; $this->e['w'] = $this->e; $this->e[] = $this->e['w']['h']; $t += count($this->e['w']) + count($this->e); } return $t; } }
function hondo($n) { $t = 0; for ($i = 0; $i < $n; $i++) { $a = ['x' => ['y' => ['z' => $i]]]; $a['x']['y']['z'] = $a['x']; $t += is_int($a['x']['y']['z']['y']['z']) ? 1 : 0; } return $t; }
function suma1($n) { $t = 0; for ($i = 0; $i < $n; $i++) { $a = ['x' => ['n' => $i, 'm' => 1]]; if ($a['x'] === ['n' => $a['x']['n']++, 'm' => 1]) $t++; } return $t; }
echo (new Hist)->f(1000), ' ', (new Hist)->g(1000), ' ', hondo(1000), ' ', suma1(1000), "\n";
// 7. foreach sobre un elemento que es una referencia, y una tabla que se mete en si misma por otra referencia.
function porref($n) { $a = [[1, 2, 3], 5]; $r = &$a[0]; $s = 0; for ($i = 0; $i < $n; $i++) { $r[0] = 1; foreach ($a as $v) { $r[0] = 99; if (is_array($v)) $s += $v[0]; } } return $s; }
function dentro($n) { $t = 0; $a = []; $b = &$a; for ($i = 0; $i < $n; $i++) { $a = [$i]; $a['k'] = $b; $t += count($a['k']); $a = [$i, 1]; $a[] = $b; $t += count($a[2]) * 10; $a = [$i, 1]; $a[1] = $b; $t += count($a[1]) * 100; } return $t; }
echo porref(1000), ' ', dentro(1000), "\n";
