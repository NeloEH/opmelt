<?php
/* Metodos, propiedades estaticas y constantes en bucles: lo que cambia de una clase a otra, tipos, referencias, null, clases hijas y redefiniciones. */
set_error_handler(function ($n, $m) { echo "[$m]"; return true; });
const UNO = 1.5; define('TABLA', [3, 1, 4, 1, 5]);
class A {
	const K = 7; const T = ['a' => 1, 5 => 2.5, 'z' => 'x']; const TXT = 'hola'; public static $n = 0; public static int $e = 1; public static float $f = 0.5; public static ?int $o = null; protected static $c = []; public static $r = 1; public $p = 3; public ?int $nulo = null; public int $sin;
	private function fib($n) { return $n < 2 ? $n : $this->fib($n - 1) + $this->fib($n - 2); }
	function doble($x) { return $x * 2; }
	function llama($x) { return $this->doble($x) + 1; }
	static function est(int $x): int { return $x % 7 ? self::est($x - 1) + 1 : 0; }
	static function tarde($x) { return static::cual($x); }
	static function cual($x) { return $x + 1; }
	function nada() {}
	function usa($n) { $s = 0; for ($i = 0; $i < $n; $i++) { $s += $this->fib($i % 9) + $this->llama($i) + $this->doble($i * 0.5) + self::est($i) + static::cual($i) + self::tarde($i); $this->nada(); if ($this->nada() === null) $s++; } return $s; }
	function estat($n) {
		for ($i = 0; $i < $n; $i++) { self::$n += $i; self::$e++; self::$f *= 1.25; ++static::$n; self::$c[$i % 5] = $i; self::$c['k' . $i % 2] = self::$n; if (isset(self::$o)) self::$o += self::K; elseif ($i > 3) self::$o = $i; $x = self::$e--; self::$e += 2; $y = static::K + self::T[5]; self::$r .= $i; }
		return [self::$n, self::$e, self::$f, self::$c, self::$o, $x ?? null, $y ?? null, self::$r];
	}
	function props($n) { $k = 0; for ($i = 0; $i < $n; $i++) { if (isset($this->p)) $k += $this->p; if (isset($this->nulo)) $k += 100; if (isset($this->sin)) $k += 1000; if ($i == 4) $this->nulo = 1; if ($i == 6) $this->sin = 2; if ($i == 8) { unset($this->p); } } return $k; }
}
class B extends A { const K = 70; function doble($x) { return $x * 3; } static function cual($x) { return $x + 2; } public static $n = 1000; }
class C extends A { function doble($x) { return "$x" . 1; } static function cual($x) { return self::K . $x; } function nada() { return 5; } }
function otra(A $o, $n) { $s = 0; for ($i = 0; $i < $n; $i++) { $s += $o->doble($i) + $o->llama($i) + A::est($i) + B::cual($i) + UNO + TABLA[$i % 5] + A::K + A::T['a'] + PHP_INT_SIZE; $o->nada(); A::$e += 1; B::$n -= 2; } return $s; }
for ($v = 0; $v < 4; $v++) foreach ([new A, new B, new C, new A] as $o) {
	foreach ([[$o, 'usa', 12], [$o, 'estat', 9], [$o, 'props', 12]] as [$x, $m, $n]) try { echo get_class($o), " $m ", json_encode($x->$m($n)), "\n"; } catch (Throwable $e) { echo get_class($e), ' ', $e->getMessage(), "\n"; }
	try { echo json_encode(otra($o, 15)), "\n"; } catch (Throwable $e) { echo $e->getMessage(), "\n"; } if ($v == 1) { $ref = &A::$n; $ref2 = &A::$f; } if ($v == 2) { A::$n = 'x'; A::$e = PHP_INT_MAX - 3; }
	if (A::$e > 1 << 40 && $v == 3) A::$e = 5; A::$r = $v; if ($v == 3) A::$n = 1;
}
function tipada($n) { for ($i = 0; $i < $n; $i++) A::$e = $i * 0.5; } foreach ([1, 9] as $n) try { tipada($n); echo A::$e, "\n"; } catch (Throwable $e) { echo $e->getMessage(), "\n"; }
function sinclase($n) { $s = 0; for ($i = 0; $i < $n; $i++) $s += NoHay::$x; return $s; } try { sinclase(3); } catch (Throwable $e) { echo $e->getMessage(), "\n"; }
function nulo($o, $n) { $s = 0; for ($i = 0; $i < $n; $i++) $s += $o->doble($i); return $s; } foreach ([new A, null, new B, 5, new C] as $o) try { for ($i = 0; $i < 5; $i++) echo nulo($o, 20), ' '; } catch (Throwable $e) { echo $e->getMessage(), "\n"; }
class SinValor { public static array $t; public static int $e; static function lee($n) { $s = 0; for ($i = 0; $i < $n; $i++) { if (isset(self::$t)) $s++; if (empty(self::$e)) $s++; if ($i > 4) $s += self::$t[0]; } return $s; } static function suma($n) { $s = 0; for ($i = 0; $i < $n; $i++) { if (!isset(self::$e)) $s++; if ($i > 3) $s += self::$e; } return $s; } }
foreach ([3, 9] as $n) foreach (['lee', 'suma'] as $m) try { echo SinValor::$m($n), "\n"; } catch (Throwable $e) { echo $e->getMessage(), "\n"; }
