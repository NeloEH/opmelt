<?php
/* examen.php [caso] [vueltas]: programas apartados. No se miran sus tiempos mientras se mejora el recompilador; solo al final, con la version de antes y la nueva. */
function abanico(int $n): array {
	$p = range(0, $n - 1); $q = $p; $s = $p; $signo = 1; $max = 0; $suma = 0;
	while (true) {
		$q0 = $p[0];
		if ($q0 !== 0) { for ($i = 1; $i < $n; $i++) $q[$i] = $p[$i]; $v = 1; while (true) { $qq = $q[$q0]; if ($qq === 0) { $suma += $signo * $v; if ($v > $max) $max = $v; break; } $q[$q0] = $q0; if ($q0 >= 3) { $i = 1; $j = $q0 - 1; do { $t = $q[$i]; $q[$i] = $q[$j]; $q[$j] = $t; $i++; $j--; } while ($i < $j); } $q0 = $qq; $v++; } }
		if ($signo === 1) { $t = $p[0]; $p[0] = $p[1]; $p[1] = $t; $signo = -1; }
		else { $t = $p[1]; $p[1] = $p[2]; $p[2] = $t; $signo = 1; for ($i = 2; $i < $n; $i++) { $x = $s[$i]; if ($x !== 0) { $s[$i] = $x - 1; break; } if ($i === $n - 1) return [$suma, $max]; $s[$i] = $i; $t = $p[0]; for ($j = 0; $j <= $i; $j++) $p[$j] = $p[$j + 1]; $p[$i + 1] = $t; } }
	}
}
function celda(int $i, int $j): float { return 1.0 / ((($i + $j) * ($i + $j + 1) >> 1) + $i + 1); }
function por_a(array $v, int $n): array { $r = []; for ($i = 0; $i < $n; $i++) { $s = 0.0; for ($j = 0; $j < $n; $j++) $s += celda($i, $j) * $v[$j]; $r[] = $s; } return $r; }
function por_t(array $v, int $n): array { $r = []; for ($i = 0; $i < $n; $i++) { $s = 0.0; for ($j = 0; $j < $n; $j++) $s += celda($j, $i) * $v[$j]; $r[] = $s; } return $r; }
function espectro(int $n): float { $u = array_fill(0, $n, 1.0); $v = $u; for ($i = 0; $i < 5; $i++) { $v = por_t(por_a($u, $n), $n); $u = por_t(por_a($v, $n), $n); } $a = $b = 0.0; for ($i = 0; $i < $n; $i++) { $a += $u[$i] * $v[$i]; $b += $v[$i] * $v[$i]; } return sqrt($a / $b); }

class Cache {
	private array $d = []; public int $hay = 0; public int $falta = 0; public function __construct(private int $max) {}
	public function lee(string $k): ?int { if (!array_key_exists($k, $this->d)) { $this->falta++; return null; } $v = $this->d[$k]; unset($this->d[$k]); $this->d[$k] = $v; $this->hay++; return $v; }
	public function pon(string $k, int $v): void { unset($this->d[$k]); $this->d[$k] = $v; if (count($this->d) > $this->max) { foreach ($this->d as $x => $_) { unset($this->d[$x]); break; } } }
}
function usa_cache(int $n): array { $c = new Cache(100); $s = 9; $t = 0; for ($i = 0; $i < $n; $i++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $k = 'k' . (($s >> 9) % 23) * (($s >> 16) % 17); $v = $c->lee($k); if ($v === null) { $v = strlen($k) * $i % 101; $c->pon($k, $v); } $t += $v; } return [$t, $c->hay, $c->falta]; }

function a_json(mixed $x): string {
	if ($x === null) return 'null'; if (is_bool($x)) return $x ? 'true' : 'false'; if (is_int($x)) return (string) $x;
	if (is_string($x)) { $r = '"'; for ($i = 0, $n = strlen($x); $i < $n; $i++) { $c = $x[$i]; if ($c === '"' || $c === '\\') $r .= '\\' . $c; elseif ($c === "\n") $r .= '\n'; else $r .= $c; } return $r . '"'; }
	$l = []; if (array_is_list($x)) { foreach ($x as $v) $l[] = a_json($v); return '[' . implode(',', $l) . ']'; }
	foreach ($x as $k => $v) $l[] = a_json((string) $k) . ':' . a_json($v); return '{' . implode(',', $l) . '}';
}
function comun(string $a, string $b): string { $n = strlen($a); $m = strlen($b); $t = [array_fill(0, $m + 1, 0)]; for ($i = 1; $i <= $n; $i++) { $t[$i] = [0]; for ($j = 1; $j <= $m; $j++) $t[$i][$j] = $a[$i - 1] === $b[$j - 1] ? $t[$i - 1][$j - 1] + 1 : max($t[$i - 1][$j], $t[$i][$j - 1]); } $r = ''; $i = $n; $j = $m; while ($i > 0 && $j > 0) { if ($a[$i - 1] === $b[$j - 1]) { $r = $a[$i - 1] . $r; $i--; $j--; } elseif ($t[$i - 1][$j] >= $t[$i][$j - 1]) $i--; else $j--; } return $r; }

function maquina(string $p, string $en): string {
	$c = array_fill(0, 300, 0); $sal = []; $pi = []; $n = strlen($p); for ($i = 0; $i < $n; $i++) { if ($p[$i] === '[') $pi[] = $i; elseif ($p[$i] === ']') { $j = array_pop($pi); $sal[$i] = $j; $sal[$j] = $i; } }
	$o = ''; $x = 0; $e = 0;
	for ($i = 0; $i < $n; $i++) switch ($p[$i]) { case '>': $x++; break; case '<': $x--; break; case '+': $c[$x] = $c[$x] + 1 & 255; break; case '-': $c[$x] = $c[$x] - 1 & 255; break; case '.': $o .= chr($c[$x]); break; case ',': $c[$x] = isset($en[$e]) ? ord($en[$e++]) : 0; break; case '[': if ($c[$x] === 0) $i = $sal[$i]; break; case ']': if ($c[$x] !== 0) $i = $sal[$i]; break; }
	return $o;
}
function mezcla(array $a): array { $n = count($a); if ($n < 2) return $a; $m = $n >> 1; $b = mezcla(array_slice($a, 0, $m)); $c = mezcla(array_slice($a, $m)); $r = []; $i = $j = 0; $nb = count($b); $nc = count($c); while ($i < $nb && $j < $nc) { if ($b[$i] <= $c[$j]) $r[] = $b[$i++]; else $r[] = $c[$j++]; } while ($i < $nb) $r[] = $b[$i++]; while ($j < $nc) $r[] = $c[$j++]; return $r; }

class Coleccion { public function __construct(protected array $x) {} public function cambia(callable $f): static { $r = []; foreach ($this->x as $k => $v) $r[$k] = $f($v, $k); return new static($r); } public function filtra(callable $f): static { $r = []; foreach ($this->x as $k => $v) if ($f($v)) $r[$k] = $v; return new static($r); } public function suma(callable $f): int { $s = 0; foreach ($this->x as $v) $s += $f($v); return $s; } }
function mochila(array $p, array $v, int $c): array { $n = count($p); $t = []; for ($i = 0; $i <= $n; $i++) for ($w = 0; $w <= $c; $w++) { if ($i === 0 || $w === 0) $t[$i][$w] = 0; elseif ($p[$i - 1] <= $w) $t[$i][$w] = max($v[$i - 1] + $t[$i - 1][$w - $p[$i - 1]], $t[$i - 1][$w]); else $t[$i][$w] = $t[$i - 1][$w]; } $r = []; for ($i = $n, $w = $c; $i > 0; $i--) if ($t[$i][$w] !== $t[$i - 1][$w]) { $r[] = $i - 1; $w -= $p[$i - 1]; } return [$t[$n][$c], $r]; }
function marcas(string $t, array $d): string { $r = ''; $p = 0; while (($a = strpos($t, '{{', $p)) !== false) { $b = strpos($t, '}}', $a); if ($b === false) break; $r .= substr($t, $p, $a - $p); $k = trim(substr($t, $a + 2, $b - $a - 2)); $v = $d; foreach (explode('.', $k) as $q) $v = $v[$q] ?? ''; $r .= htmlspecialchars((string) $v); $p = $b + 2; } return $r . substr($t, $p); }

$casos = [
	'abanico' => fn() => abanico(8), 'espectro' => fn() => round(espectro(110), 9), 'cache' => fn() => usa_cache(60000),
	'a_json' => function () { static $d; if (!$d) for ($i = 0; $i < 700; $i++) $d[] = ['id' => $i, 'nombre' => "Artículo \"$i\"\n", 'ok' => $i % 3 === 0, 'etiquetas' => ['a', 'b' . $i, null], 'medidas' => ['alto' => $i * 7, 'ancho' => $i % 11]]; $s = a_json($d); if (json_decode($s, true) !== $d) return 'MAL'; return md5($s); },
	'comun' => fn() => md5(comun(str_repeat('abcde fghij klmno ', 22), str_repeat('bcdxe fgzhi jklmo ', 22))), 'maquina' => fn() => maquina('++++++++[>++++[>++>+++>+++>+<<<<-]>+>+>->>+[<]<-]>>.>---.+++++++..+++.>>.<-.<.+++.------.--------.>>+.>++.' . str_repeat('[-]+++++++++++[>+++++++++++[>+++++++<-]<-]', 30), ''),
	'mezcla' => function () { $a = []; $s = 21; for ($i = 0; $i < 12000; $i++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $a[] = $s % 50000; } return md5(implode(',', mezcla($a))); },
	'coleccion' => function () { $s = 0; for ($i = 0; $i < 12; $i++) $s += (new Coleccion(range(1, 5000)))->cambia(fn($v, $k) => $v * 3 + $k * 2)->filtra(fn($v) => $v % 2 === 0)->suma(fn($v) => $v & 1023); return $s; },
	'mochila' => fn() => mochila([12, 7, 11, 8, 9, 6, 5, 14, 23, 31, 17, 4, 19, 22, 13, 9, 27, 35, 3, 16, 21, 10, 18, 29], [24, 13, 23, 15, 16, 11, 9, 28, 41, 60, 33, 6, 37, 40, 25, 19, 50, 66, 4, 30, 43, 18, 33, 55], 260),
	'marcas' => function () { static $t; $t ??= str_repeat("<p>{{ usuario.nombre }} vive en {{usuario.ciudad.nombre}} y pagó {{ total }} {{ falta }}</p>\n", 900); return md5(marcas($t, ['usuario' => ['nombre' => 'Ana <b>', 'ciudad' => ['nombre' => 'Lima']], 'total' => 1200])); },
];
require __DIR__ . '/mide_caso.php';
