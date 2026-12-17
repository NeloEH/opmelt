<?php
declare(strict_types=1);
/* Cada efecto debe ocurrir una sola vez y en el mismo orden que en PHP normal. Se compara la salida. */
function di(string ...$x): void { echo implode(' ', $x), "\n"; }
class D { public static int $n = 0; public function __construct(public string $k) {} public function __destruct() { self::$n++; echo "~{$this->k} "; } }
function sumaYLanza(int &$r): int { $r++; if ($r % 3 === 0) throw new LogicException("l$r"); return $r; }
function conFinally(int &$f, int &$r): string { try { return 'ok' . sumaYLanza($r); } catch (LogicException $e) { return $e->getMessage(); } finally { $f++; } }
$r = $f = 0; for ($i = 0; $i < 10; $i++) echo conFinally($f, $r), ' '; di("r=$r", "f=$f");
function destruye(): string { $a = new D('a'); $b = new D('b'); $a = $b; $b = null; $c = [new D('c')]; $c = 1; return 'fin'; }
di(destruye(), (string) D::$n);
function lanzaEnDestructor() { $x = new class { public function __destruct() { throw new RuntimeException('destructor'); } }; $x = null; echo 'nunca'; }
try { lanzaEnDestructor(); } catch (RuntimeException $e) { di($e->getMessage(), (string) $e->getLine()); }
class P { public ?int $n = null; public readonly array $ro; private(set) string $as = 'x'; public string $h { get => strtoupper($this->h); set(string $v) { $this->h = $v . '!'; } } public function __construct() { $this->ro = [1]; $this->h = 'gancho'; }
  public function pon($v) { $this->n = $v; } public function ro() { $this->ro = [2]; } public function as($v) { $this->as = $v; } }
$p = new P; $p->pon(5); $p->pon(null); foreach (['pon' => '7', 'ro' => null, 'as' => 'y'] as $m => $v) { try { $p->$m($v); di($m, 'bien'); } catch (Error $e) { di(get_class($e), $e->getMessage()); } }
try { $p->as = 'fuera'; } catch (Error $e) { di($e->getMessage()); } di($p->h, $p->as);
function ref(array &$a, $k) { $a[$k] = ($a[$k] ?? 0) + 1; return $a; }
$a = []; foreach (['1', 1, '01', 1.7 <=> 1.2, 'x', ''] as $k) $b = ref($a, $k); var_dump($b === $a, array_keys($a));
function claves($a, $k) { return [isset($a[$k]), empty($a[$k]), $a[$k] ?? 'falta']; }
echo json_encode([claves(['5' => 0], '5'), claves(['05' => 1], '05'), claves([null => 2], null), claves('texto', 1), claves(['a' => null], 'a'), claves([1], true)]), "\n";
function aviso($a) { return [@$a['no'], $a['si']]; } set_error_handler(function ($n, $m, $f, $l) { echo "[aviso $m:$l] "; return true; });
function sinDefinir($b) { if ($b) $z = 1; $y = $z; return [$y, $z ?? 'nada', $b['q']]; } echo json_encode([aviso(['si' => 1]), sinDefinir([]), sinDefinir(1)]), "\n";
function gen($n) { try { for ($i = 0; $i < $n; $i++) { $x = yield $i => new D("g$i"); if ($x) echo "<$x>"; } return 'r'; } finally { echo 'gf '; } }
foreach (gen(3) as $k => $v) { if ($k == 1) break; } unset($v); $g = gen(2); $g->current(); $g->send('hola'); $g->next(); di($g->getReturn());
function nombrados(int $a, int $b = 2, int ...$c) { return "$a,$b," . json_encode($c); } di(nombrados(b: 5, a: 1), nombrados(1, 2, 3, 4), nombrados(...['a' => 9, 'z' => 3]));
try { nombrados('1'); } catch (TypeError $e) { di(substr($e->getMessage(), 0, 60)); }
$fi = new Fiber(function (int $x): string { $y = $x; for ($i = 0; $i < 3; $i++) $y += Fiber::suspend($y); return "f$y"; }); $v = $fi->start(1); while (!$fi->isTerminated()) $v = $fi->resume($v); di($fi->getReturn());
class M { public function __call($n, $a) { return "$n(" . count($a) . ')'; } public static function __callStatic($n, $a) { return "s$n"; } public function __get($n) { echo "get$n "; return null; } public function __isset($n) { echo "isset$n "; return true; } }
$m = new M; di($m->hola(1, 2), M::adios(), json_encode([isset($m->q), empty($m->q), $m->q ?? 'nulo']));
function lista($x) { [$a, [, $b]] = $x; ['k' => $c] = $x + ['k' => 'K']; return "$a$b$c"; } try { di(lista([1, [2, 3]])); } catch (Error $e) { di($e->getMessage()); }
function cambia() { $a = [1, 2, 3]; foreach ($a as $k => $v) { if ($v == 1) $a[] = 4; echo $v; } foreach ($a as $k => &$w) $w *= 2; unset($w); return implode(',', $a); } di(cambia());
function desborda() { $x = PHP_INT_MAX; $x++; $y = PHP_INT_MIN; $z = $y - 1; return var_export([$x, $z, PHP_INT_MAX + 1, 7 % -3, -7 % 3, 0.1 + 0.2 == 0.3, '10' == '1e1', 'abc' == 0, null ?? 'n'], true); } di(desborda());
function extra() { return func_get_args(); } di(json_encode(extra(1, [2], new ArrayObject([3]))));
static fn() => 1; $s = 0; $h = function () use (&$s) { static $c = 0; $c++; $s += $c; return $c; }; for ($i = 0; $i < 4; $i++) $h(); di((string) $s);
echo 'destruidos ', D::$n, "\n";
