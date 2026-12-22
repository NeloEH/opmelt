<?php
/* Fase 2: operaciones con tipos deducidos. La salida con codigo nativo debe ser identica a la de PHP. */
function suma_limite($n) { $s = PHP_INT_MAX - 5; for ($i = 0; $i < $n; $i++) { $s = $s + 1; } return $s; }         // pasa a decimal al desbordar
function resta_limite($n) { $s = PHP_INT_MIN + 3; for ($i = 0; $i < $n; $i++) { $s -= 1; } return $s; }
function mul_grande() { $x = 1; for ($i = 0; $i < 70; $i++) { $x = $x * 3; } return $x; }
function inc_limite() { $x = PHP_INT_MAX - 2; for ($i = 0; $i < 5; $i++) { $x++; } return $x; }
function dec_limite() { $x = PHP_INT_MIN + 2; for ($i = 0; $i < 5; $i++) { --$x; } return $x; }
function mezcla($a) { $s = 0; for ($i = 0; $i < 10; $i++) { $s = $s + $a; } return $s; }                              // $a puede ser cualquier cosa
function ref() { $s = 0; $r = &$s; for ($i = 0; $i < 10; $i++) { $s = $s + $i; $r = $r * 2; } return $s; }
function sin_definir() { for ($i = 0; $i < 3; $i++) { $s = @$s + $i; } return $s; }
function global_() { global $g; for ($i = 0; $i < 5; $i++) { $g = $g + $i; } return $g; }
function por_ref(&$x) { for ($i = 0; $i < 5; $i++) { $x = $x + $i; } }
function compara($n) { $c = 0; for ($i = -$n; $i <= $n; $i++) { if ($i < 3) $c++; if ($i == 2) $c += 10; if ($i !== 5) $c += 100; if ($i <= -1) $c--; } return $c; }
function modulo($n) { $s = 0; for ($i = -$n; $i < $n; $i++) { $s = $s + $i % 7; } return $s; }
function entero_texto($n) { $s = 0; for ($i = 0; $i < $n; $i++) { $s += $i; } return $s . '/' . gettype($s); }
function fib($n) { return $n < 2 ? $n : fib($n - 1) + fib($n - 2); }
function tipado(int $a, int $b): int { $c = $a * $b; return $c + $a - $b; }
function asigna() { $x = 'texto'; $x = 5; for ($i = 0; $i < 3; $i++) { $y = $i; $x = $y + 1; } return [$x, $y]; }
function bucle_grande() { $s = 0; for ($i = 0; $i < 2000; $i++) { $s = ($s + $i * 3) % 1000003; } return $s; }
$g = 10; $p = 1;
por_ref($p);
foreach ([suma_limite(3), suma_limite(10), resta_limite(10), mul_grande(), inc_limite(), dec_limite(), mezcla(2), mezcla(2.5), mezcla("3"), mezcla(true),
          ref(), sin_definir(), global_(), $p, compara(20), modulo(30), entero_texto(100), fib(15), tipado(7, 3), tipado(1000, -1),
          asigna(), bucle_grande()] as $k => $v) {
  echo $k, ': ', var_export($v, true), "\n";
}
try { echo tipado(PHP_INT_MAX, 2), "\n"; } catch (TypeError $e) { echo get_class($e), ': ', $e->getMessage(), "\n"; }
if (function_exists("nativo_info")) fwrite(STDERR, json_encode(nativo_info()) . "\n");
