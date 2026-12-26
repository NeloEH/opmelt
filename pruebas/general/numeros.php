<?php
// numeros.php: programas cortos escritos para Opmelt, cada uno con un tipo de trabajo que cualquier aplicacion PHP puede hacer. Uso: numeros.php <caso> [vueltas].
// Imprime el resultado (tiene que ser el mismo en nativo) y, por stderr, el tiempo de CPU de la mejor vuelta y de la mediana.
function primos(int $n): int { $k = 0; for ($i = 2; $i < $n; $i++) { $p = 1; for ($j = 2; $j * $j <= $i; $j++) if ($i % $j === 0) { $p = 0; break; } $k += $p; } return $k; }
function criba(int $n): int { $a = []; for ($i = 0; $i <= $n; $i++) $a[] = true; for ($i = 2; $i * $i <= $n; $i++) if ($a[$i]) for ($j = $i * $i; $j <= $n; $j += $i) $a[$j] = false; $k = 0; for ($i = 2; $i <= $n; $i++) if ($a[$i]) $k++; return $k; }
function matriz(int $n): float {
	$a = $b = $c = []; for ($i = 0; $i < $n; $i++) for ($j = 0; $j < $n; $j++) { $a[$i][$j] = ($i * 7 + $j) % 11 / 3; $b[$i][$j] = ($i + $j * 5) % 13 / 7; $c[$i][$j] = 0.0; }
	for ($i = 0; $i < $n; $i++) for ($j = 0; $j < $n; $j++) { $s = 0.0; for ($k = 0; $k < $n; $k++) $s += $a[$i][$k] * $b[$k][$j]; $c[$i][$j] = $s; }
	$t = 0.0; foreach ($c as $f) foreach ($f as $v) $t += $v; return $t;
}
function mandelbrot(int $w): int { $t = 0; for ($y = 0; $y < $w; $y++) for ($x = 0; $x < $w; $x++) { $a = $b = 0.0; $p = $x / $w * 3.0 - 2.0; $q = $y / $w * 2.0 - 1.0; for ($i = 0; $i < 60; $i++) { $c = $a * $a - $b * $b + $p; $b = 2.0 * $a * $b + $q; $a = $c; if ($a * $a + $b * $b > 4.0) break; } $t += $i; } return $t; }
function fibonacci(int $n): int { return $n < 2 ? $n : fibonacci($n - 1) + fibonacci($n - 2); }
function ackermann(int $m, int $n): int { if ($m === 0) return $n + 1; if ($n === 0) return ackermann($m - 1, 1); return ackermann($m - 1, ackermann($m, $n - 1)); }
function mcd(int $a, int $b): int { while ($b !== 0) { $t = $a % $b; $a = $b; $b = $t; } return $a; }
function coprimos(int $n): int { $k = 0; for ($i = 1; $i < $n; $i++) for ($j = 1; $j < $i; $j++) if (mcd($i, $j) === 1) $k++; return $k; }
function ordena(array $a): array { $n = count($a); for ($s = $n >> 1; $s > 0; $s >>= 1) for ($i = $s; $i < $n; $i++) { $v = $a[$i]; for ($j = $i; $j >= $s && $a[$j - $s] > $v; $j -= $s) $a[$j] = $a[$j - $s]; $a[$j] = $v; } return $a; }
function suma_texto(string $s): int { $a = 1; $b = 0; for ($i = 0, $n = strlen($s); $i < $n; $i++) { $a = ($a + ord($s[$i])) % 65521; $b = ($b + $a) % 65521; } return $b << 16 | $a; }
function palabras(string $s): int { $k = 0; $d = false; $n = strlen($s); for ($i = 0; $i < $n; $i++) { $c = $s[$i]; if ($c === ' ' || $c === "\n" || $c === ',') $d = false; elseif (!$d) { $d = true; $k++; } } return $k; }
function distancia(string $a, string $b): int { $n = strlen($a); $m = strlen($b); $f = []; for ($j = 0; $j <= $m; $j++) $f[$j] = $j; for ($i = 1; $i <= $n; $i++) { $p = $f[0]; $f[0] = $i; for ($j = 1; $j <= $m; $j++) { $t = $f[$j]; $c = $a[$i - 1] === $b[$j - 1] ? $p : $p + 1; if ($f[$j] + 1 < $c) $c = $f[$j] + 1; if ($f[$j - 1] + 1 < $c) $c = $f[$j - 1] + 1; $f[$j] = $c; $p = $t; } } return $f[$m]; }
class Cuerpo { public function __construct(public float $x, public float $y, public float $z, public float $vx, public float $vy, public float $vz, public float $m) {} }
class Sistema {
	private array $c = []; private int $pasos = 0;
	function __construct(int $n) { for ($i = 0; $i < $n; $i++) $this->c[] = new Cuerpo($i * 1.5, $i * $i * 0.3, -$i * 0.7, 0.01 * $i, 0.02, -0.01 * $i, 1.0 + $i / 4); }
	function avanza(float $dt, int $veces): float {
		for ($v = 0; $v < $veces; $v++) {
			$n = count($this->c);
			for ($i = 0; $i < $n; $i++) { $a = $this->c[$i]; for ($j = $i + 1; $j < $n; $j++) { $b = $this->c[$j]; $x = $a->x - $b->x; $y = $a->y - $b->y; $z = $a->z - $b->z; $d = $x * $x + $y * $y + $z * $z; $k = $dt / ($d * sqrt($d)); $a->vx -= $x * $b->m * $k; $a->vy -= $y * $b->m * $k; $a->vz -= $z * $b->m * $k; $b->vx += $x * $a->m * $k; $b->vy += $y * $a->m * $k; $b->vz += $z * $a->m * $k; } }
			for ($i = 0; $i < $n; $i++) { $a = $this->c[$i]; $a->x += $dt * $a->vx; $a->y += $dt * $a->vy; $a->z += $dt * $a->vz; } $this->pasos++;
		}
		$e = 0.0; foreach ($this->c as $a) $e += 0.5 * $a->m * ($a->vx * $a->vx + $a->vy * $a->vy + $a->vz * $a->vz); return $e;
	}
}
class Azar { private int $s = 12345; function da(): int { $this->s = ($this->s * 1103515245 + 12345) & 0x7fffffff; return $this->s; } function pi(int $n): float { $k = 0; for ($i = 0; $i < $n; $i++) { $x = $this->da() / 2147483647; $y = $this->da() / 2147483647; if ($x * $x + $y * $y <= 1.0) $k++; } return 4 * $k / $n; } }
class Vida { private array $g = []; function __construct(private int $w, private int $h) { $s = 7; for ($i = 0; $i < $w * $h; $i++) { $s = ($s * 16807) % 2147483647; $this->g[$i] = $s % 3 === 0 ? 1 : 0; } }
	function paso(): int { $n = $this->g; $k = 0; for ($y = 0; $y < $this->h; $y++) for ($x = 0; $x < $this->w; $x++) { $v = 0; for ($j = -1; $j <= 1; $j++) for ($i = -1; $i <= 1; $i++) if ($i !== 0 || $j !== 0) $v += $this->g[(($y + $j + $this->h) % $this->h) * $this->w + ($x + $i + $this->w) % $this->w]; $c = $this->g[$y * $this->w + $x]; $n[$y * $this->w + $x] = $v === 3 || ($c === 1 && $v === 2) ? 1 : 0; $k += $n[$y * $this->w + $x]; } $this->g = $n; return $k; } }
function factura(array $l): array { $t = 0; $iva = 0; $d = 0; foreach ($l as $x) { $b = $x['precio'] * $x['cantidad']; if ($x['cantidad'] > 10) { $r = intdiv($b * 5, 100); $d += $r; $b -= $r; } $t += $b; $iva += (int) round($b * 0.18); } return [$t, $iva, $d]; }
function plantilla(array $l): string { $s = ''; foreach ($l as $i => $x) { $s .= '<li class="' . ($i % 2 ? 'par' : 'non') . '">' . htmlspecialchars($x['nombre']) . ': ' . number_format($x['precio'] / 100, 2) . '</li>'; } return $s; }
function lineas(int $n): array { $l = []; for ($i = 0; $i < $n; $i++) $l[] = ['nombre' => 'Artículo <' . $i . '>', 'precio' => 100 + $i * 37 % 900, 'cantidad' => $i % 17]; return $l; }
function mezclado(int $n): array { $a = []; $s = 42; for ($i = 0; $i < $n; $i++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $a[] = $s % 100000; } return $a; }
$txt = str_repeat("El veloz murcielago comia feliz cardillo, y el kiwi.\n", 4000);
$casos = [
	'primos' => fn() => primos(300000), 'criba' => fn() => criba(1500000), 'matriz' => fn() => round(matriz(110), 6), 'mandelbrot' => fn() => mandelbrot(300), 'fibonacci' => fn() => fibonacci(30), 'ackermann' => fn() => ackermann(2, 700),
	'mcd' => fn() => coprimos(900), 'ordena' => function () { static $m; return md5(implode(',', ordena($m ??= mezclado(60000)))); }, 'suma_texto' => fn() => suma_texto($txt) + suma_texto($txt) + suma_texto($txt), 'palabras' => fn() => palabras($txt) + palabras($txt) + palabras($txt),
	'distancia' => fn() => distancia(substr($txt, 0, 1100), substr($txt, 13, 1000)), 'cuerpos' => fn() => round((new Sistema(5))->avanza(0.001, 12000), 9), 'azar' => fn() => (new Azar)->pi(500000), 'vida' => function () { $v = new Vida(96, 64); $k = 0; for ($i = 0; $i < 12; $i++) $k += $v->paso(); return $k; },
	'factura' => function () { static $l; $l ??= lineas(3000); $r = []; for ($i = 0; $i < 60; $i++) $r = factura($l); return implode(' ', $r); }, 'plantilla' => function () { static $l; $l ??= lineas(3000); $r = ''; for ($i = 0; $i < 12; $i++) $r = md5($r . plantilla($l)); return $r; },
];
$f = $casos[$argv[1] ?? ''] ?? null; if (!$f) { echo implode(' ', array_keys($casos)), "\n"; exit; }
$cpu = function () { $r = getrusage(); return $r['ru_utime.tv_sec'] * 1e3 + $r['ru_utime.tv_usec'] / 1e3; }; $ms = []; $r0 = null;
for ($v = (int) ($argv[2] ?? 7); $v > 0; $v--) { $t = $cpu(); $r = $f(); $ms[] = $cpu() - $t; if ($r0 !== null && $r !== $r0) { echo "CAMBIA ENTRE VUELTAS\n"; exit(1); } $r0 = $r; }
sort($ms); echo $argv[1], ' ', json_encode($r0), "\n"; fprintf(STDERR, "%s %.2f %.2f\n", $argv[1], $ms[0], $ms[intdiv(count($ms), 2)]);
