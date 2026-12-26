<?php
// aritmetica.php: todas las operaciones con numeros, con variables y con literales, sobre todos los pares de valores limite. La salida con codigo nativo
// tiene que ser identica a la de PHP (pruebas/aritmetica.sh), avisos y excepciones incluidos.
set_error_handler(function ($n, $m) { global $av; $av .= "[$m]"; return true; });
$V = [0, 1, -1, 2, 3, -3, 7, 63, 64, 65, -64, 255, PHP_INT_MAX, PHP_INT_MIN, PHP_INT_MAX - 1, PHP_INT_MIN + 1, 1 << 32, -(1 << 31), 0.0, -0.0, 1.0, -1.0, 0.5, -2.5, 1e18, 9.2233720368547758e18, -9.2233720368547758e18, 1e19, 1e300, -1e300, 5e-324, NAN, INF, -INF, null, true, false, '5', '-3.5', 'abc', '', [], [1]];
$B = ['+', '-', '*', '/', '%', '<<', '>>', '|', '&', '^', '<', '<=', '==', '!=', '===', '!=='];
$L = ['0', '1', '-1', '3', '64', '9223372036854775807', '0.0', '0.5', '-2.0', '1e300', '"5"'];
$c = "<?php\n"; $f = []; $n = 0;
foreach ($B as $o) { $c .= "function b$n(\$a, \$b) { return \$a $o \$b; }\nfunction s$n(\$a, \$b) { if (\$a $o \$b) return 'si'; return 'no'; }\n"; $f[] = "b$n"; $f[] = "s$n"; foreach ($L as $k => $l) { $c .= "function k{$n}_$k(\$a) { return \$a $o $l; }\nfunction q{$n}_$k(\$a) { return $l $o \$a; }\n"; $f[] = "k{$n}_$k"; $f[] = "q{$n}_$k"; } $n++; }
foreach (array_slice($B, 0, 10) as $o) { $c .= "function a$n(\$a, \$b) { \$a $o= \$b; return \$a; }\nfunction v$n(\$a, \$b) { \$x = (\$a $o= \$b); return [\$x, \$a]; }\nfunction r$n(\$a, \$b) { \$p = &\$a; \$a $o= \$b; return \$p; }\n"; array_push($f, "a$n", "v$n", "r$n"); foreach ($L as $k => $l) { $c .= "function l{$n}_$k(\$a) { \$a $o= $l; return \$a; }\n"; $f[] = "l{$n}_$k"; } $n++; }
$c .= "function no(\$a) { return ~\$a; }\nfunction en(\$a) { return (int) \$a; }\nfunction de(\$a) { return (float) \$a; }\nfunction me(\$a) { return -\$a; }\nfunction td(\$a, \$b) { return (\$a + \$b) * 2 / 3 - (int) (\$a * 0.5); }\n"; array_push($f, 'no', 'en', 'de', 'me', 'td');
if (($argv[1] ?? '') === 'escribe') { file_put_contents($argv[2], $c); exit; }
require $argv[1]; $t = fn($x) => is_float($x) ? 'd' . bin2hex(strrev(pack('d', is_nan($x) ? NAN : $x))) : serialize($x); $h = 0;
foreach ($f as $g) { $dos = (new ReflectionFunction($g))->getNumberOfParameters() === 2; foreach ($V as $i => $a) foreach ($dos ? $V : [0] as $j => $b) { $av = ''; try { $x = $dos ? $g($a, $b) : $g($a); $x = is_array($x) ? implode('/', array_map($t, $x)) : $t($x); } catch (Throwable $e) { $x = $e::class . ':' . $e->getMessage(); } echo "$g $i $j $x $av\n"; $h++; } }
fprintf(STDERR, "%d casos, %s\n", $h, function_exists('nativo_es_nativa') ? count(array_filter($f, 'nativo_es_nativa')) . ' de ' . count($f) . ' funciones nativas' : 'PHP');
