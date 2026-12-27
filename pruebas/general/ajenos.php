<?php
/* ajenos.php [caso] [vueltas]: programas de otro tipo que los de numeros.php: arboles, colas, analizadores, tablas de tablas y objetos. Con ellos se buscan mejoras; examen.php se guarda para el final. */
final class Nodo { public ?Nodo $iz = null; public ?Nodo $de = null; public function __construct(public int $v) {} }
function siembra(int $h, int $v = 1): Nodo { $n = new Nodo($v); if ($h > 0) { $n->iz = siembra($h - 1, $v * 2); $n->de = siembra($h - 1, $v * 2 + 1); } return $n; }
function recorre(Nodo $n): int { $s = $n->v; if ($n->iz !== null) $s += recorre($n->iz); if ($n->de !== null) $s ^= recorre($n->de); return $s; }
function arboles(int $h, int $veces): int { $s = 0; for ($i = 0; $i < $veces; $i++) $s = ($s + recorre(siembra($h))) & 0x7fffffff; return $s; }

/* Analizador lexico: lista de [tipo, texto, linea]. */
function lexico(string $t): array {
	$r = []; $n = strlen($t); $i = 0; $l = 1;
	while ($i < $n) {
		$c = $t[$i];
		if ($c === ' ' || $c === "\t") { $i++; continue; }
		if ($c === "\n") { $l++; $i++; continue; }
		if (($c >= 'a' && $c <= 'z') || ($c >= 'A' && $c <= 'Z') || $c === '_') { $p = $i; while ($i < $n && (($t[$i] >= 'a' && $t[$i] <= 'z') || ($t[$i] >= 'A' && $t[$i] <= 'Z') || $t[$i] === '_')) $i++; $r[] = ['nombre', substr($t, $p, $i - $p), $l]; continue; }
		if ($c >= '0' && $c <= '9') { $v = 0; while ($i < $n && $t[$i] >= '0' && $t[$i] <= '9') { $v = $v * 10 + ord($t[$i]) - 48; $i++; } $r[] = ['numero', $v, $l]; continue; }
		$r[] = ['signo', $c, $l]; $i++;
	}
	return $r;
}

final class Monticulo {
	private array $h = []; private int $n = 0;
	public function vacio(): bool { return $this->n === 0; }
	public function mete(int $clave, int $dato): void { $i = $this->n++; while ($i > 0) { $p = ($i - 1) >> 1; if ($this->h[$p][0] <= $clave) break; $this->h[$i] = $this->h[$p]; $i = $p; } $this->h[$i] = [$clave, $dato]; }
	public function saca(): array { $r = $this->h[0]; $x = $this->h[--$this->n]; $i = 0; $n = $this->n; while (($j = 2 * $i + 1) < $n) { if ($j + 1 < $n && $this->h[$j + 1][0] < $this->h[$j][0]) $j++; if ($x[0] <= $this->h[$j][0]) break; $this->h[$i] = $this->h[$j]; $i = $j; } $this->h[$i] = $x; return $r; }
}
function rutas(int $an, int $al): int {
	$coste = []; $s = 7; for ($i = 0; $i < $an * $al; $i++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $coste[] = 1 + $s % 9; }
	$d = array_fill(0, $an * $al, PHP_INT_MAX); $d[0] = 0; $m = new Monticulo; $m->mete(0, 0);
	while (!$m->vacio()) {
		[$k, $u] = $m->saca(); if ($k > $d[$u]) continue; $x = $u % $an; $y = intdiv($u, $an);
		foreach ([[1, 0], [-1, 0], [0, 1], [0, -1]] as [$dx, $dy]) { $a = $x + $dx; $b = $y + $dy; if ($a < 0 || $b < 0 || $a >= $an || $b >= $al) continue; $v = $b * $an + $a; $c = $k + $coste[$v]; if ($c < $d[$v]) { $d[$v] = $c; $m->mete($c, $v); } }
	}
	return $d[$an * $al - 1];
}

/* Filas a texto y de texto a filas. */
function a_texto(array $filas): string { $s = ''; foreach ($filas as $f) { $l = ''; foreach ($f as $k => $v) { if ($l !== '') $l .= ';'; $l .= $k . '=' . $v; } $s .= $l . "\n"; } return $s; }
function de_texto(string $t): array { $r = []; foreach (explode("\n", $t) as $l) { if ($l === '') continue; $f = []; foreach (explode(';', $l) as $p) { [$k, $v] = explode('=', $p); $f[$k] = $v; } $r[] = $f; } return $r; }

final class Eslabon { public $sig = null; public $val; public function __construct($v) { $this->val = $v; } }
function lista(int $n): int { $p = null; for ($i = 0; $i < $n; $i++) { $e = new Eslabon($i); $e->sig = $p; $p = $e; } $q = null; while ($p !== null) { $s = $p->sig; $p->sig = $q; $q = $p; $p = $s; } $t = 0; $i = 0; for ($e = $q; $e !== null; $e = $e->sig) { $t += $e->val * ($i++ % 3); } while ($q !== null) { $s = $q->sig; $q->sig = null; $q = $s; } return $t; }

function reinas(int $n, int $f = 0, int $co = 0, int $d1 = 0, int $d2 = 0): int { if ($f === $n) return 1; $t = 0; for ($c = 0; $c < $n; $c++) { $a = 1 << $c; $b = 1 << ($f + $c); $e = 1 << ($f - $c + $n); if (($co & $a) || ($d1 & $b) || ($d2 & $e)) continue; $t += reinas($n, $f + 1, $co | $a, $d1 | $b, $d2 | $e); } return $t; }

/* Agrupar y sumar por claves de texto. */
function agrupa(array $filas): array {
	$r = []; foreach ($filas as $f) { $k = $f['pais']; if (!isset($r[$k])) $r[$k] = ['veces' => 0, 'total' => 0, 'max' => 0, 'ciudades' => []]; $r[$k]['veces']++; $r[$k]['total'] += $f['importe']; if ($f['importe'] > $r[$k]['max']) $r[$k]['max'] = $f['importe']; $c = $f['ciudad']; $r[$k]['ciudades'][$c] = ($r[$k]['ciudades'][$c] ?? 0) + 1; }
	ksort($r); return $r;
}
function ventas(int $n): array { $p = ['pe', 'bo', 'cl', 'ar', 'co', 'mx']; $r = []; $s = 3; for ($i = 0; $i < $n; $i++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $r[] = ['id' => $i, 'pais' => $p[$s % 6], 'ciudad' => 'c' . ($s >> 8) % 40, 'importe' => $s % 1000]; } return $r; }

/* Laberinto en anchura con una lista como cola. */
function laberinto(int $n): int {
	$m = []; $s = 11; for ($y = 0; $y < $n; $y++) { $f = []; for ($x = 0; $x < $n; $x++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $f[] = ($s >> 16) % 4 === 0 && $x + $y > 0 ? '#' : '.'; } $m[] = $f; }
	$v = []; $c = [[0, 0, 0]]; $v['0,0'] = true; $u = 0; $k = 0;
	for ($i = 0; $i < count($c); $i++) { [$x, $y, $d] = $c[$i]; $u = $d; $k++; foreach ([[$x + 1, $y], [$x - 1, $y], [$x, $y + 1], [$x, $y - 1]] as $p) { [$a, $b] = $p; if (!isset($m[$b][$a]) || $m[$b][$a] === '#') continue; $w = "$a,$b"; if (isset($v[$w])) continue; $v[$w] = true; $c[] = [$a, $b, $d + 1]; } }
	return $u * 100000 + $k;
}

function codifica(string $t): string { $a = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'; $r = ''; $n = strlen($t); for ($i = 0; $i < $n; $i += 3) { $x = ord($t[$i]) << 16 | ($i + 1 < $n ? ord($t[$i + 1]) << 8 : 0) | ($i + 2 < $n ? ord($t[$i + 2]) : 0); $r .= $a[$x >> 18] . $a[$x >> 12 & 63] . ($i + 1 < $n ? $a[$x >> 6 & 63] : '=') . ($i + 2 < $n ? $a[$x & 63] : '='); } return $r; }

/* Prefijos: tablas dentro de tablas, por referencia. */
function prefijos(array $pal): int { $raiz = []; foreach ($pal as $p) { $n = &$raiz; for ($i = 0, $l = strlen($p); $i < $l; $i++) { $c = $p[$i]; if (!isset($n[$c])) $n[$c] = []; $n = &$n[$c]; } $n['.'] = true; unset($n); } $k = 0; $pila = [$raiz]; while ($pila) { $n = array_pop($pila); foreach ($n as $c => $h) { if ($c === '.') $k++; else { $k += 3; $pila[] = $h; } } } return $k; }

$fuente = str_repeat("function suma(a, b) { return a + b * 128; }\nif (total >= 1000) { total = total - 37; }\n\tx_y = suma(total, 42) % 7;\n", 120);
$casos = [
	'arboles' => fn() => arboles(12, 6), 'lexico' => function () use ($fuente) { $s = 0; $l = lexico($fuente); foreach ($l as $x) $s += is_int($x[1]) ? $x[1] : strlen($x[1]) + $x[2]; return [$s, count($l), $l[700]]; },
	'rutas' => fn() => rutas(70, 60), 'a_texto' => function () { static $f; $f ??= ventas(4000); return md5(a_texto($f)); }, 'de_texto' => function () { static $t; $t ??= a_texto(ventas(3000)); $r = de_texto($t); return [count($r), $r[17]]; },
	'lista' => fn() => lista(60000), 'reinas' => fn() => reinas(8), 'agrupa' => function () { static $f; $f ??= ventas(12000); return md5(serialize(agrupa($f))); }, 'laberinto' => fn() => laberinto(90), 'codifica' => fn() => md5(codifica($fuente . $fuente)),
	'prefijos' => function () { static $p; if (!$p) { $s = 5; for ($i = 0; $i < 3000; $i++) { $s = ($s * 1103515245 + 12345) & 0x7fffffff; $p[] = dechex($s) . dechex($s >> 7); } } return prefijos($p); },
];
require __DIR__ . '/mide_caso.php';
