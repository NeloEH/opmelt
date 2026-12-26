<?php
// calculo.php: una aplicacion PHP cualquiera, sin Drupal ni WordPress, para probar el camino completo detector -> recompilador (pruebas/detecta-nativo.sh).
// Tiene de todo: un bucle de numeros pesado, texto, arrays y objetos. Solo los bucles de numeros deberian salir como candidatos.
function primos(int $n): int { $k = 0; for ($i = 2; $i < $n; $i++) { $p = 1; for ($j = 2; $j * $j <= $i; $j++) { if ($i % $j === 0) { $p = 0; break; } } $k += $p; } return $k; }
function mandelbrot(int $w): int {
	$t = 0;
	for ($y = 0; $y < $w; $y++) for ($x = 0; $x < $w; $x++) { $a = $b = 0.0; $p = $x / $w * 3.0 - 2.0; $q = $y / $w * 2.0 - 1.0; for ($i = 0; $i < 60; $i++) { $c = $a * $a - $b * $b + $p; $b = 2.0 * $a * $b + $q; $a = $c; if ($a * $a + $b * $b > 4.0) break; } $t += $i; }
	return $t;
}
class Informe { private array $f = []; function anade(string $n, int $v): static { $this->f[$n][] = $v; return $this; } function texto(): string { ksort($this->f); $s = ''; foreach ($this->f as $n => $v) $s .= sprintf("%s=%d;", ucfirst($n), array_sum($v)); return $s; } }
function informe(int $n): string { $s = ''; for ($i = 0; $i < $n; $i++) { $o = new Informe; for ($j = 0; $j < 30; $j++) $o->anade('clave' . $j % 7, $j); $s = md5($s . $o->texto()); } return $s; }
$t = hrtime(true); echo primos(400000), ' ', mandelbrot(300), ' ', informe(8000), "\n";
fprintf(STDERR, "%.0f ms\n", (hrtime(true) - $t) / 1e6);
