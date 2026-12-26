<?php
/* Casos dificiles para la version en registros: todo lo que obliga a volver a la version de siempre a mitad de un bucle. Se imprime todo y se compara con PHP. */
set_error_handler(function ($n, $m) { echo "[aviso $m]"; return true; });
function ver($n, $f) { for ($i = 0; $i < 4; $i++) { echo $n, ' ', $i, ': '; try { var_dump($f($i)); } catch (Throwable $e) { echo get_class($e), ': ', $e->getMessage(), ' en ', $e->getLine(), "\n"; } } }
function desborda($n, $p) { $a = $p; for ($i = 0; $i < $n; $i++) { $a += PHP_INT_MAX >> 3; } return $a; }
function desborda_mul(int $n) { $a = 3; for ($i = 0; $i < $n; $i++) $a *= 7; return $a; }
function desborda_inc() { $r = []; for ($i = PHP_INT_MAX - 3, $k = 0; $k < 6; $k++) { $r[] = $i; $i++; } for ($i = PHP_INT_MIN + 3, $k = 0; $k < 6; $k++) { $r[] = $i; $i--; } return $r; }
function falta(array $a) { $s = 0; for ($i = 0; $i < 12; $i++) $s += $a[$i]; return $s; }
function falta_texto(string $t) { $s = ''; for ($i = -2; $i < 8; $i++) $s .= $t[$i] === 'a' ? 'A' : '-'; return $s; }
function cambia(array $a) { $s = 0; foreach ($a as $k => $v) { $s = $s + $v; $s = $s * 2; } return $s; }
function suma_lista($a) { $s = 0; $n = count($a); for ($i = 0; $i < $n; $i++) $s += $a[$i]; return $s; }
function resto0($n) { $s = 0; for ($i = 5; $i > -2; $i--) $s += $n % $i; return $s; }
function resto_menos($n) { $s = 0; for ($i = 3; $i >= -3; $i--) if ($i) $s = $s * 10 + $n % $i; return $s; }
function resto_min() { $s = 0; $m = PHP_INT_MIN; for ($i = -1; $i < 0; $i++) $s += $m % $i; return $s; }
function divide($n) { $r = []; for ($i = 4; $i >= 0; $i--) $r[] = $n / $i; return $r; }
function entera($n) { $r = []; for ($i = 4; $i >= -1; $i--) $r[] = intdiv($n, $i); return $r; }
function mueve($n) { $r = []; for ($i = 0; $i < 70; $i += 9) { $r[] = $n << $i; $r[] = $n >> $i; } return $r; }
function mueve_neg($n) { $r = 0; for ($i = 2; $i > -2; $i--) $r += $n << $i; return $r; }
function referencia(&$x, $n) { for ($i = 0; $i < $n; $i++) $x += $i; return $x; }
function ref_tabla(array &$a) { for ($i = 0, $n = count($a); $i < $n; $i++) $a[$i] = $a[$i] * 2; }
function comparte(array $a) { $b = $a; for ($i = 0; $i < 5; $i++) $b[$i] = $b[$i] + 100; $c = $b; for ($i = 0; $i < 5; $i++) $c[$i]++; return [$a, $b, $c]; }
function anida(array $m) { $c = $m; for ($i = 0; $i < 3; $i++) for ($j = 0; $j < 3; $j++) { $m[$i][$j] += $i * $j; $m[$i][$j] = $m[$i][$j] / 2; $m[$j][$i]++; } return [$c, $m]; }
function huecos() { $a = []; for ($i = 0; $i < 10; $i++) $a[$i * 3] = $i; for ($i = 0; $i < 10; $i++) unset($a[$i]); for ($i = 0; $i < 5; $i++) $a[] = $i; return $a; }
function alreves() { $a = []; for ($i = 9; $i >= 0; $i--) $a[$i] = $i * $i; return $a; }
function sin_definir($c) { for ($i = 0; $i < 3; $i++) { if ($c) $x = $i; echo $x ?? 'nada', ';'; $y = $x + 1; } return $y; }
function con_null($n) { $x = null; for ($i = 0; $i < $n; $i++) { if ($x === null) $x = 5; else $x += 1.5; } return $x; }
function textos($t) { $s = 0; for ($i = 0; $i < 4; $i++) $s = $t + $i; return $s; }
function crecen() { $r = []; $s = 'Az'; for ($i = 0; $i < 4; $i++) { $r[] = $s; $s++; } $t = '9'; for ($i = 0; $i < 3; $i++) { $r[] = $t; $t++; } return $r; }
function lanza($n) { $s = 0; try { for ($i = 0; $i < $n; $i++) { $s += $i; if ($i == 5) throw new Exception("en $i con $s"); } } catch (Exception $e) { $s = -$s; echo $e->getMessage(), ' '; } return $s; }
function lanza_dentro($n) { $s = 0; $i = 0; for ($i = 0; $i < 9; $i++) { try { $s += intdiv(100, $n - $i); } catch (DivisionByZeroError $e) { $s += 1000; } } return [$s, $i]; }
class Tipado { public int $e = 1; public float $d = 0.5; public ?int $q = null; public array $t = [1, 2, 3]; public readonly int $r; public $libre = 1; function __construct() { $this->r = 7; }
	function suma($v) { for ($i = 0; $i < 4; $i++) { $this->e += $v; $this->d += $v; $this->t[$i] = $this->e; } return [$this->e, $this->d, $this->t]; }
	function solo() { for ($i = 0; $i < 3; $i++) $this->r = $i; }
	function sinp() { $s = 0; for ($i = 0; $i < 3; $i++) $s += $this->nohay; return $s; }
	function libre($v) { for ($i = 0; $i < 5; $i++) $this->libre = $this->libre * $v; return $this->libre; }
	function magia($n) { $s = 0; for ($i = 0; $i < $n; $i++) $s += $this->q; return $s; } }
class Magica { private $d = []; public $ve = 0; function __get($n) { $this->ve++; return $this->ve; } function __set($n, $v) { echo "<$n=$v>"; } function va() { $s = 0; for ($i = 0; $i < 5; $i++) { $s += $this->x; $this->y = $s; } return $s; } }
class Gancho { public int $g { get => $this->g * 2; set => $value + 1; } function va() { $this->g = 1; for ($i = 0; $i < 4; $i++) $this->g += $i; return $this->g; } }
class Muere { public $n; public static $l = ''; function __construct($n) { $this->n = $n; } function __destruct() { self::$l .= $this->n . ','; } }
function destruye() { Muere::$l = ''; $x = 0; for ($i = 0; $i < 4; $i++) { $x = new Muere($i); $x = $i * 2; } return Muere::$l . $x; }
function destruye_tabla() { Muere::$l = ''; $a = [0, 0, 0]; for ($i = 0; $i < 3; $i++) $a[$i] = new Muere($i); for ($i = 0; $i < 3; $i++) $a[$i] = $i; return Muere::$l . implode($a); }
function honda(int $n): int { return $n === 0 ? 0 : 1 + honda($n - 1); }
function honda_mal(int $n): int { if ($n === 0) return intdiv(1, 0); return 1 + honda_mal($n - 1); }
function ovf(int $n): int { return $n <= 1 ? 1 : $n * ovf($n - 1); }
function mixta(int $n) { if ($n < 2) return 1.5; return $n % 2 ? $n : mixta($n - 1) + 1; }
function flota(float $x, int $n): float { return $n == 0 ? $x : flota($x * 1.5, $n - 1); }
function logica(int $a, bool $b): bool { return $b ? !logica($a, false) : $a > 3; }
function mal_tipo(int $n): int { $x = $n / 2; return $x; }
function usa_puras($n) { $s = 0; for ($i = 0; $i < $n; $i++) { $s += honda($i) + flota($i, 3); if (logica($i, true)) $s++; } return $s; }
function usa_mal($n) { $s = 0; for ($i = $n; $i < $n + 5; $i++) $s += ovf($i); return $s; }
function usa_mal2($n) { $s = 0; for ($i = 0; $i < 4; $i++) $s += mal_tipo($n + $i); return $s; }
function usa_mal3($v) { $s = 0; for ($i = 0; $i < 4; $i++) $s += honda($v); return $s; }
function nan_inf() { $r = []; $x = 1e308; for ($i = 0; $i < 3; $i++) { $x *= 10; $r[] = $x; $r[] = $x - $x; $y = $x - $x; $r[] = $y == $y; $r[] = $y < 1; $r[] = $y > 1; $r[] = $y != 0; if ($y) $r[] = 'si'; $r[] = -0.0 * $i; } return $r; }
function a_entero() { $r = []; foreach ([1.9, -1.9, 1e30, NAN, INF, -0.0, 9.3e18, 4.5] as $x) { $r[] = (int) $x; $r[] = (int) ($x * 2); } for ($i = 0; $i < 3; $i++) { $f = $i * 0.7; $r[] = (int) $f; } return $r; }
function clave_decimal() { $a = [10, 20, 30]; $s = 0; for ($x = 0.0; $x < 3; $x += 0.5) $s += $a[$x]; return $s; }
function clave_rara() { $a = [10, 20, 30, '' => 5]; $s = 0; foreach ([true, false, null, '1', 2] as $k) $s += $a[$k]; return $s; }
function letras($t) { $r = []; for ($i = 0, $n = strlen($t); $i < $n; $i++) { $c = $t[$i]; $r[] = ord($c) + ($c === 'a') + ($c == '0') * 2 + ($c ? 4 : 0); if ($c >= 'a' && $c <= 'z') $r[] = $c; $r[] = (int) $c; $d = $c . $c; $r[] = $d; } return $r; }
function escribe_texto($t) { for ($i = 0; $i < 3; $i++) { $t[$i] = 'x'; $c = $t[$i]; $t[$i + 1] = $c; } return $t; }
function iguales() { $r = ''; $v = [0, 1, 0.0, 1.0, null, true, false, '0', 'a', '']; for ($i = 0; $i < 10; $i++) for ($j = 0; $j < 10; $j++) { $a = $v[$i]; $b = $v[$j]; $r .= ($a == $b ? 1 : 0) . ($a === $b ? 1 : 0) . ($a < $b ? 1 : 0) . ($a <= $b ? 1 : 0) . ' '; } return $r; }
function interr() { $r = []; for ($i = 0; $i < 3; $i++) { $r[] = [1 <=> $i, 1.5 <=> $i, ~$i, -$i, +$i, !$i, $i ?: 'x', $i ?? 'y', $i ** 2, $i ** 0.5, $i ^ 5, $i | 8, $i & 1, $i . '']; } return $r; }
function interruptor($n) { $s = 0; for ($i = 0; $i < $n; $i++) switch ($i % 5) { case 0: $s += 1; break; case 1: $s += 10; case 2: $s += 100; break; case 3: continue 2; default: $s *= 2; } return $s; }
function partidas($n) { $r = 0; for ($i = 0; $i < $n; $i++) $r += match (true) { $i < 2 => 1, $i < 4 => 2.5, default => $i }; return $r; }
function estatica() { static $n = 0; for ($i = 0; $i < 5; $i++) $n += $i; return $n; }
function global_() { global $gg; for ($i = 0; $i < 5; $i++) $gg += $i; return $gg; }
function cierre() { $s = 0; $f = function ($x) use (&$s) { $s += $x; }; for ($i = 0; $i < 5; $i++) { $f($i); $s = $s * 2; } return $s; }
function por_ref() { $a = [1, 2, 3]; foreach ($a as &$v) $v *= 2; unset($v); $b = &$a[1]; $c = $a; for ($i = 0; $i < 3; $i++) $c[$i] = $i * 100; return [$a, $c, $b]; }
function sobre_si() { $a = [1, 2, 3]; for ($i = 0; $i < 3; $i++) $a[] = $a[$i] + $a[count($a) - 1]; for ($i = 0; $i < 3; $i++) $a[$i] = $a; return count($a, 1); }
function vacia_tabla() { $a = null; for ($i = 0; $i < 3; $i++) $a[$i] = $i; $b = ''; $r = 0; for ($i = 0; $i < 3; $i++) $r += isset($a[$i]) + isset($a[$i + 2]) + isset($b[$i]) + empty($a[$i]); return [$a, $r]; }
function lista() { $r = 0; foreach ([[1, 2], [3, 4], [5]] as [$a, $b]) $r += $a * $b; return $r; }
function cuenta_mal($x) { $s = 0; for ($i = 0; $i < 2; $i++) $s += count($x); return $s; }
function largo_mal($x) { $s = 0; for ($i = 0; $i < 2; $i++) $s += strlen($x); return $s; }
function raices() { $r = 0; for ($i = -2; $i < 5; $i++) { $q = sqrt($i); $r += is_nan($q) ? 1 : $q + sin($i) * cos($i) + floor($i / 2) + abs($i) + min($i, 2) + max($i, 2) + fmod($i, 2) + min($i, 1.5); } return $r; }
function ultimo_max() { $t = PHP_INT_MAX; $a = []; $a[$t] = 1; for ($i = 0; $i < 2; $i++) $a[] = $i; return $a; }
$gg = 1; register_shutdown_function(function () { var_dump($GLOBALS['ultima'], $GLOBALS['i']); });
ver('desborda', fn($i) => desborda(12, $i)); ver('desborda_mul', fn($i) => desborda_mul(20 + $i * 5)); ver('desborda_inc', fn() => desborda_inc());
ver('falta', fn($i) => falta(range(0, 10 + $i))); ver('falta_texto', fn($i) => falta_texto(str_repeat('ab', $i))); ver('cambia', fn($i) => cambia([[1, 2, 3], [1, 2.5, 3], [1, '4', 2], [1, null, true]][$i]));
ver('suma_lista', fn($i) => suma_lista([[1, 2, 3], [1.5, 2, 3], ['1', ' 2', 3], [1, 'x', 3]][$i])); ver('suma_lista2', fn($i) => suma_lista([[1, []], [new ArrayObject], [PHP_INT_MAX, 1], [3 => 1]][$i]));
ver('resto0', fn($i) => resto0(17 + $i)); ver('resto_menos', fn($i) => resto_menos(-17 + $i * 10)); ver('resto_min', fn() => resto_min()); ver('divide', fn($i) => divide(8 + $i)); ver('entera', fn($i) => entera($i ? $i * 7 : PHP_INT_MIN)); ver('mueve', fn($i) => mueve($i * 77 - 100)); ver('mueve_neg', fn($i) => mueve_neg($i));
ver('referencia', function ($i) { $x = [0, 1.5, '7', PHP_INT_MAX][$i]; referencia($x, 5); $y = &$x; referencia($y, 3); return $x; }); ver('ref_tabla', function ($i) { $a = [[1, 2, 3], [1, 2.5], ['3', null], [PHP_INT_MAX]][$i]; $b = $a; ref_tabla($a); return [$a, $b]; });
ver('comparte', fn() => comparte([1, 2, 3, 4, 5])); ver('anida', fn($i) => anida([[1, 2, 3], [4, 5, 6 + $i], [7, 8, 9]])); ver('huecos', fn() => huecos()); ver('alreves', fn() => alreves()); ver('sin_definir', fn($i) => sin_definir($i > 1)); ver('con_null', fn($i) => con_null($i)); ver('textos', fn($i) => textos(['5', '1.5', 'x', '7z'][$i])); ver('crecen', fn() => crecen());
ver('lanza', fn($i) => lanza($i * 3)); ver('lanza_dentro', fn($i) => lanza_dentro($i)); ver('tipado', fn($i) => (new Tipado)->suma([1, 2.0, 1.5, PHP_INT_MAX][$i])); ver('solo', fn() => (new Tipado)->solo()); ver('sinp', fn() => (new Tipado)->sinp()); ver('libre', fn($i) => (new Tipado)->libre([2, 2.5, PHP_INT_MAX, '3'][$i])); ver('magia', fn($i) => (new Tipado)->magia($i));
ver('Magica', fn() => (new Magica)->va()); ver('Gancho', fn() => (new Gancho)->va()); ver('destruye', fn() => destruye()); ver('destruye_tabla', fn() => destruye_tabla());
ver('honda', fn($i) => honda([10, 1000, 30000, 60000][$i])); ver('honda_mal', fn($i) => honda_mal($i * 10)); ver('ovf', fn($i) => ovf(18 + $i)); ver('mixta', fn($i) => mixta($i)); ver('flota', fn($i) => flota($i, 5)); ver('usa_puras', fn($i) => usa_puras($i * 5)); ver('usa_mal', fn($i) => usa_mal(16 + $i)); ver('usa_mal2', fn($i) => usa_mal2($i)); ver('usa_mal3', fn($i) => usa_mal3([3, 3.0, '3', 3.5][$i]));
ver('nan_inf', fn() => nan_inf()); ver('a_entero', fn() => a_entero()); ver('clave_decimal', fn() => clave_decimal()); ver('clave_rara', fn() => clave_rara()); ver('letras', fn($i) => letras(['a0z', "\0\xff", 'é1', ''][$i])); ver('escribe_texto', fn() => escribe_texto('hola')); ver('iguales', fn() => iguales()); ver('interr', fn() => interr()); ver('interruptor', fn($i) => interruptor($i * 7)); ver('partidas', fn($i) => partidas($i * 2));
ver('estatica', fn() => estatica()); ver('global', fn() => global_()); ver('cierre', fn() => cierre()); ver('por_ref', fn() => por_ref()); ver('sobre_si', fn() => sobre_si()); ver('vacia_tabla', fn() => vacia_tabla()); ver('lista', fn() => lista()); ver('cuenta_mal', fn($i) => cuenta_mal([[1, 2], new ArrayObject([1]), 'x', null][$i])); ver('largo_mal', fn($i) => largo_mal(['abc', 12, null, []][$i])); ver('raices', fn() => raices()); ver('ultimo_max', fn() => ultimo_max());
$t = 0; $u = [5, 6, 7]; for ($i = 0; $i < 3; $i++) { $t += $u[$i]; $GLOBALS['t'] = $t * 2; $u[] = $t; } var_dump($t, $u); $r1 = &$t; for ($i = 0; $i < 3; $i++) { $t += $i; $r1 *= 2; } var_dump($t);
$ultima = 0; for ($i = 0; $i < 7; $i++) $ultima += $i * 2;   // lo ultimo del archivo: al terminar, las globales tienen que estar al dia
