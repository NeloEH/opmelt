<?php
// muestra-valida.php <caso>: casos de resultado conocido para validar opmelt.muestrea.
//   aritmetica: casi todo el tiempo en un bucle de enteros (>= 90 % de las muestras dentro de ese bucle).
//   interna: un bucle que llama a md5(str_repeat()) con cadenas grandes (la mayoria, clase «interna» desde ese bucle).
//   dos: dos bucles iguales de N y 3N vueltas en la misma funcion (cociente de muestras entre 2,4 y 3,6).
//   llamadas: un bucle que llama a una funcion PHP corta: el trabajo sale en la funcion llamada (A propio) y en el bucle como inclusivo.
//   generador: un foreach sobre un generador; cierre: array_map con un cierre (el trabajo sale en el cierre); excepcion: un bucle que lanza y captura.
function aritmetica(int $n): int { $s = 0; for ($i = 0; $i < $n; $i++) { $s += ($i * 3) % 7; } return $s; }
function interna(int $n): string { $h = ''; for ($i = 0; $i < $n; $i++) { $h = md5(str_repeat($h . 'x', 400000)); } return $h; }
function dos(int $n): int {
	$s = 0;
	for ($i = 0; $i < $n; $i++) { $s += ($i * 5) % 11; }
	$m = 3 * $n;   // fuera del bucle: con «$j < 3 * $n» el segundo bucle hacia una multiplicacion mas por vuelta y el cociente esperado ya no era 3
	for ($j = 0; $j < $m; $j++) { $s += ($j * 5) % 11; }
	return $s;
}
function corta(int $x): int { return ($x * 7) % 13; }
function llamadas(int $n): int { $s = 0; for ($i = 0; $i < $n; $i++) { $s += corta($i); } return $s; }
function gen(int $n) { for ($i = 0; $i < $n; $i++) { yield ($i * 3) % 7; } }
function generador(int $n): int { $s = 0; foreach (gen($n) as $v) { $s += $v; } return $s; }
function cierre(int $n): int { $s = 0; for ($k = 0; $k < 20; $k++) { $s += array_sum(array_map(fn($x) => ($x * 3) % 7, range(1, $n / 20))); } return $s; }
function excepcion(int $n): int { $s = 0; for ($i = 0; $i < $n; $i++) { try { if ($i % 2) throw new RuntimeException('x'); $s++; } catch (RuntimeException $e) { $s--; } } return $s; }
$c = $argv[1] ?? 'aritmetica';
echo match ($c) { 'aritmetica' => aritmetica(200000000), 'interna' => interna(1500), 'dos' => dos(120000000), 'llamadas' => llamadas(30000000), 'generador' => generador(30000000), 'cierre' => cierre(20000000), 'excepcion' => excepcion(5000000) }, "\n";
