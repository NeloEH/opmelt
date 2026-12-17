<?php
function suma($a, $b = 2) { return $a + $b; }
function fib($n) { return $n < 2 ? $n : fib($n - 1) + fib($n - 2); }
class Caja { private $v = []; function pon($k, $x) { $this->v[$k][] = $x; return $this; } function todo() { return $this->v; }
  function __get($n) { return "magia $n"; } }
function gen($n) { try { for ($i = 0; $i < $n; $i++) { $r = yield $i => $i * 2; if ($r) echo "recibe $r\n"; } return 'fin'; } finally { echo "cierra\n"; } }
function falla($x) { try { if ($x > 1) throw new Exception("e$x"); echo "sin error\n"; return 1; } catch (Exception $e) { echo $e->getMessage(), "\n"; return 2; } finally { echo "siempre\n"; } }
function &refe(array &$a) { $a['z'] ??= 5; return $a['z']; }
echo suma(1), suma(2, 3), "\n", fib(15), "\n";
$c = new Caja; print_r($c->pon('a', 1)->pon('a', 2)->pon('b', 3)->todo()); echo $c->nada, "\n";
foreach (gen(3) as $k => $v) echo "$k=$v\n"; $g = gen(2); $g->current(); $g->send('hola'); $g->next(); $g->next(); echo $g->getReturn(), "\n";
falla(1); falla(2); $a = []; $r = &refe($a); $r++; print_r($a);
$s = 0; foreach ([1, 2, 3] as $x) { switch ($x) { case 1: $s += 10; break; case 2: $s += 20; break; default: $s += 5; } } echo $s, "\n";
echo match (true) { $s > 30 => 'mas', default => 'menos' }, "\n"; echo implode(',', array_map(fn($x) => $x ** 2, [1, 2, 3])), "\n";
$t = microtime(true); fib(27); fprintf(STDERR, "fib27 %.1f ms\n", (microtime(true) - $t) * 1000);
if (function_exists('nativo_info')) fprintf(STDERR, "%s\n", json_encode(nativo_info()));
