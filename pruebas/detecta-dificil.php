<?php
// detecta-dificil.php: lo que mas facil seria romper con una senal: include y eval() que se liberan sin parar, fibras que se cruzan, generadores, cierres, destructores,
// excepciones, sleep y un proceso hijo. Con el muestreo al minimo (1 ms) la salida tiene que ser la misma que sin detector.
$d = sys_get_temp_dir() . '/dd' . getmypid(); mkdir($d); for ($i = 0; $i < 50; $i++) file_put_contents("$d/$i.php", "<?php \$x$i = 0; for (\$q = 0; \$q < 20; \$q++) \$x$i += \$q; " . ($i % 3 ? 'if ($q > 5) return ' . $i . '; ' : '') . "return \$x$i;"); $s = 0;
for ($k = 0; $k < 1500; $k++) for ($i = 0; $i < 50; $i++) $s += include "$d/$i.php"; echo "include $s\n";
$s = 0; for ($i = 0; $i < 150000; $i++) $s += eval('return ' . $i % 7 . ';'); echo "eval $s\n";
class Lento { public $context; private int $n = 0; function stream_open($p, $m, $o, &$q) { return true; } function stream_read($c) { if ($this->n++ >= 2) return ''; $t = hrtime(true); while (hrtime(true) - $t < 3e5); Fiber::suspend($this->n); return 'ab'; } function stream_eof() { return $this->n > 2; } function stream_stat() { return []; } function stream_close() {} }
stream_wrapper_register('lento', 'Lento'); $s = '';
for ($k = 0; $k < 300; $k++) { $f = []; for ($i = 0; $i < 4; $i++) { $f[$i] = new Fiber(fn() => file_get_contents("lento://$i")); $f[$i]->start(); } while (array_filter($f, fn($x) => !$x->isTerminated())) foreach ([2, 0, 3, 1] as $i) if (!$f[$i]->isTerminated()) $f[$i]->resume(); foreach ($f as $x) $s .= strlen($x->getReturn()); } echo 'fibras ', md5($s), "\n";
function g($n) { try { for ($i = 0; $i < $n; $i++) yield $i; } finally { $GLOBALS['fin'] = ($GLOBALS['fin'] ?? 0) + 1; } } function h($n) { yield from g($n); yield from g(3); }
$s = 0; for ($k = 0; $k < 20000; $k++) foreach (h(30) as $v) { $s += $v; if ($v === 25) break; } echo "generadores $s $fin\n";
class D { static int $n = 0; public $o; function __destruct() { self::$n += strlen(str_repeat('x', 50)); } function __call($m, $a) { return count($a); } } $s = 0;
for ($i = 0; $i < 400000; $i++) { $a = new D; $a->o = $i % 5 ? null : $a; $s += $a->nada(1, 2); $c = function () use ($a) { static $z = 0; return ++$z; }; $s += $c(); try { if ($i % 3 === 0) throw new LogicException('x'); } catch (LogicException) { $s++; } } unset($a, $c); gc_collect_cycles(); echo "destructores $s ", D::$n, "\n";
class P { public int $v = 1 { get => $this->v + 1; set => $value * 2; } } class Q extends P { public int $v = 1 { get => parent::$v::get() + 1; set { parent::$v::set($value); } } }
$q = new Q; $c = fn($x) => $x + 1; $s = 0; for ($i = 0; $i < 700000; $i++) { $q->v = $i % 5; $s += $q->v + $c->__invoke($i % 3); } echo "temporales $s\n";
if (function_exists('socket_create_pair') && socket_create_pair(AF_UNIX, SOCK_STREAM, 0, $k)) { socket_set_option($k[0], SOL_SOCKET, SO_RCVTIMEO, ['sec' => 0, 'usec' => 20000]); for ($i = 0; $i < 10; $i++) { $x = 0; while ($x++ < 30000); if (@socket_recv($k[0], $b, 10, 0) !== false || socket_last_error($k[0]) !== SOCKET_EAGAIN) echo "socket cortado\n"; socket_clear_error($k[0]); } }
$t = hrtime(true); for ($i = 0; $i < 20; $i++) { $x = 0; while ($x++ < 30000); if (sleep(0) !== 0) echo "sleep cortado\n"; usleep(5000); } if (time_nanosleep(0, 30000000) !== true) echo "nanosleep cortado\n"; echo (hrtime(true) - $t) / 1e6 >= 130 ? "pausas enteras\n" : "PAUSAS CORTAS\n";
if (function_exists('pcntl_fork')) { $p = pcntl_fork(); if (!$p) { for ($i = 0; $i < 3000000; $i++); exit(7); } pcntl_waitpid($p, $e); echo 'hijo ', pcntl_wexitstatus($e), "\n"; }
$m = fopen('php://temp/maxmemory:1000', 'w+'); for ($i = 0; $i < 20000; $i++) fwrite($m, "linea $i\n"); rewind($m); echo 'temp ', md5(stream_get_contents($m)), "\n"; array_map('unlink', glob("$d/*")); rmdir($d);
