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
// 8. La misma tabla sacada de un elemento que es referencia a ella: la copia cuenta como otro dueno.
function deotra($n) { $a = []; $b = [&$a]; $o = new stdClass; $o->p = &$a; $s = 0; $t = 0; for ($i = 0; $i < $n; $i++) { $a = [$i]; $a[] = $b[0]; $s += count($a[1]); $a = [$i]; $a[0] = $b[0]; $s += is_int($a[0][0]) ? 10 : 0; $a = [$i, 2]; $a['k'] = $b[0]; $t += count($a['k']); $a = [$i]; $a[] = $o->p; $t += count($a[1]) * 10; } return "$s $t"; }
class Deotra { public $l = []; public $b; function f($n) { $this->b = [&$this->l]; $s = 0; for ($i = 0; $i < $n; $i++) { $this->l = [$i]; $this->l[] = $this->b[0]; $s += count($this->l[1]); $r = &$this->l; $r = [$i]; $r[] = $this->l; $s += count($r[1]) * 10; $r = [$i]; $r[0] = $this->b[0]; $s += is_int($r[0][0]) ? 100 : 0; unset($r); } return $s; } }
echo deotra(1000), ' ', (new Deotra)->f(1000), "\n";
// 9. foreach con [$x, $y] sobre una fila que es referencia a $x: al leer el segundo, la fila ya es otra.
function parte($n) { $x = []; $f = [&$x]; $s = 0; for ($i = 0; $i < $n; $i++) { $x = [[$i, 42], 9]; foreach ($f as [$x, $y]) $s += $y; $x = ['p' => ['q' => 7, 'p' => 1], 'q' => 3]; foreach ($f as $k => ['p' => $x, 'q' => $y]) $s += $y * 100 + $k; } return $s; }
set_error_handler(function ($n, $m) { static $k = 0; if ($k++ < 3) echo "[$m]"; return true; });
function parte2($n) { $s = 0; for ($i = 0; $i < $n; $i++) { $x = [8, 9]; $f = [&$x]; foreach ($f as [$x, $y]) $s += $x + ($y === null ? 100 : 0); unset($f); } return $s; }
echo parte(1000), ' ', parte2(1000), "\n"; restore_error_handler();
// 10. isset() y empty() de una propiedad de un objeto que esta en una tabla: no lo retienen.
class Vive { public $x = 1; public $l = [1]; public ?Vive $h = null; static $n = 0; static $orden = ''; function __destruct() { self::$n++; if (self::$n < 9) self::$orden .= 'D'; } }
function suelta($n, $como) { $s = 0; $a = []; for ($i = 0; $i < $n; $i++) $a[] = new Vive; Vive::$n = 0; Vive::$orden = '';
	if ($como == 0) for ($i = 0; $i < $n; $i++) { if (isset($a[$i]->x)) $s++; unset($a[$i]); if ($i == 3) Vive::$orden .= '/'; }
	elseif ($como == 1) for ($i = 0; $i < $n; $i++) { if (!empty($a[$i]->x)) $s++; unset($a[$i]); if ($i == 3) Vive::$orden .= '/'; }
	elseif ($como == 2) for ($i = 0; $i < $n; $i++) { if (isset($a[$i]->h->x)) $s++; $a[$i] = null; if ($i == 3) Vive::$orden .= '/'; }
	else for ($i = 0; $i < $n; $i++) { $b = isset($a[$i]->l[0]) && !empty($a[$i]->l); if ($b) $s++; $a[$i]->l = []; unset($a[$i]); if ($i == 3) Vive::$orden .= '/'; }
	return "$s " . Vive::$n . ' ' . Vive::$orden; }
for ($k = 0; $k < 4; $k++) echo suelta(1000, $k), $k < 3 ? ', ' : "\n";
// 11. Claves fuera de la tabla.
function lejos($n) { $s = 0; for ($i = 0; $i < $n; $i++) { $a = [$i]; $a[PHP_INT_MAX] = $i; $a[-20] = $i; $a[PHP_INT_MIN] = [$i]; $s += count($a); $b = ['x' => 1]; $b[3] = $i; $b[0] = 'z'; $s += count($b); } return $s; } echo lejos(1000), "\n";
// 12. Funciones que devuelven por referencia: la referencia se gasta y hay que soltarla. Si no, dos copias de una tabla comparten el elemento.
class Refe { public $a = [1, 2, 3, 'k' => 4]; public $f = 1.5; static $t = [5, 6]; function &f($i) { return $this->a[$i]; } function &g() { return $this->f; } static function &h($i) { return self::$t[$i]; } }
function &uno() { $x = 5; return $x; }
function refe($n) { $o = new Refe; $s = 0; $t = [1, 2, 3]; $q = 0;
	for ($i = 0; $i < $n; $i++) { $s += $o->f($i % 3); $s ^= $i; $s += 3; $s &= 0xffff; if ($o->f('k') > 3) $s++; if ($o->f(0) == 1) $s += 2; $s += $t[$o->f(1)]; $t[1] += Refe::h($i % 2); $t[1] %= 100; $s -= $i % 7; $s = $s + Refe::h(1) * 2; $q += $o->g(); $s |= 1; $o->a[2] = Refe::h(0); $u = (int) $o->f(0); $s += $u; if (uno() > 3) $s++; }
	$b = $o->a; $b[0] = 99; $b[1] = 98; $b['k'] = 97; $b[2] = 96; $c = Refe::$t; $c[0] = 95; $c[1] = 94; return "$s $q " . json_encode([$o->a, Refe::$t, $t]); }
function refu($n) { $s = 0; $m = 0; for ($i = 0; $i < $n; $i++) { if ($i == 200) $m = memory_get_usage(); if (uno() > 3) $s++; $s += uno() + 1; $s = $s ^ uno(); $s &= 0xffff; $a = 1; $s += ($b = &$a); unset($b); } return $s . (memory_get_usage() - $m > 20000 ? ' crece' : ' no crece'); }
function copia($o) { $b = $o->a; $b[0] = 99; $b[1] = 98; $b[2] = 97; return ' ' . implode(',', $o->a); }
function refa($n) { $o = new Refe; $s = 0; for ($i = 0; $i < $n; $i++) { $s += $o->f($i % 3); $s ^= $i; $s += 3; $s &= 0xffff; $s -= $i % 7; $s |= 1; $s += $i * 2; } return $s . copia($o); }
function refb($n) { $o = new Refe; $s = 0; for ($i = 0; $i < $n; $i++) { if ($o->f($i % 3) > 1) $s++; $s ^= $i; $s += 3; $s &= 0xffff; $s |= 1; } return $s . copia($o); }
function refc($n) { $o = new Refe; $s = 0; $t = [1, 2, 3, 4]; for ($i = 0; $i < $n; $i++) { $s += $t[$o->f($i % 3)]; $s ^= $i; $s += 3; $s &= 0xffff; $s |= 1; } return $s . copia($o); }
function refd($n) { $o = new Refe; $s = 0; $t = [1, 2, 3]; for ($i = 0; $i < $n; $i++) { $t[$i % 3] += $o->f($i % 3); $s ^= $i; $s += 3; $s &= 0xffff; $s |= 1; } return $s . $t[2] . copia($o); }
function refg($n) { $o = new Refe; $s = 0; for ($i = 0; $i < $n; $i++) { $s = $s + $o->f($i % 3) * 2; $s ^= $i; $s += (int) $o->f(1); $s &= 0xffff; if ($o->f(2) == 3) $s |= 1; if ($o->f(0) === 1) $s++; } return $s . copia($o); }
echo refa(9000), ' ', refb(9000), ' ', refc(9000), ' ', refd(9000), ' ', refg(9000), "\n";
echo refe(3000), ' ', refu(20000), "\n";
