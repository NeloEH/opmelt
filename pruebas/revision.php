<?php
/* Casos hallados en la revision del codigo. */
class D { public function __destruct() { echo "D\n"; } }
function izquierda() { return $GLOBALS['obj']; }
function derecha() { $v = $GLOBALS['obj']; unset($GLOBALS['obj']); return $v; }
$GLOBALS['obj'] = new D; var_dump(izquierda() === derecha()); echo "FIN\n";
class Bomba { public $ciclo; public function __destruct() { throw new Exception('gc'); } }
gc_disable(); $x = new Bomba; $x->ciclo = $x; unset($x);
$n = gc_status()['threshold'] + 4; for ($i = 0; $i < $n; ++$i) { $x = new stdClass; $x->ciclo = $x; unset($x); }
function prueba($valor) { $a = range(1, 2); $b = $a; try { gc_enable(); $a = $valor; return $a; } catch (Throwable $e) { return 'INTERIOR'; } }
try { echo prueba(0), "\n"; } catch (Throwable $e) { echo "EXTERIOR\n"; }
