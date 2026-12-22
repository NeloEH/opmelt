<?php
/* $a[clave] = valor en casos delicados: el resultado, los avisos, los destructores y la memoria deben ser los de PHP. */
class D { function __construct(public $n) {} function __destruct() { echo "~{$this->n} "; } }
set_error_handler(function ($n, $m, $f, $l) { echo "[$m:$l]"; return true; });
function p(...$x) { foreach ($x as $v) echo json_encode($v), ' '; echo "\n"; }
function casos($i) {
  $a = ['x' => 1, 'y' => 's', 0, 1, 2, '7' => 7]; $a['x'] = $i; $a[1] = "t$i"; $k = 'y'; $a[$k] = [$i]; $k = '7'; $a[$k] = 70; $k = 2; $a[$k] = 2.5; $a[$i & 1] = null; p($a);
  $b = $a; $b['x'] = 'copia'; p($a['x'], $b['x']);                      // compartido: debe separar
  $r = &$a['x']; $a['x'] = 'ref'; p($r); unset($r);                      // elemento referencia
  $c = &$a; $c['y'] = 'por c'; p($a['y']);                                // contenedor referencia
  $o = ['d' => new D("d$i")]; $o['d'] = 1; echo "|"; p($o);               // soltar un objeto: destructor en su sitio
  $s = ['s' => str_repeat('z', 3) . $i]; $s['s'] = 'nuevo'; p($s);       // soltar un texto propio
  $u = ['u' => 1]; $u['u'] = $sinDefinir; p($u);                          // valor sin definir: aviso
  $n = ['n' => 1]; $n['falta'] = 2; $n['n'] = $n; p($n);                  // insertar (Zend) y asignarse a si mismo
  $m = [1, 2]; $m[PHP_INT_MAX] = 1; try { $m[] = 2; } catch (Error $e) { p($e->getMessage()); }
  $e = 'texto'; try { $e['x'] = 1; } catch (Error $e2) { p($e2->getMessage()); } $q = 5; try { $q[0] = 1; } catch (Error $e3) { p($e3->getMessage()); } p($q);
  $g = ['a' => [1, 2]]; $h = $g['a']; $g['a'] = 3; p($h, $g);           // soltar un array compartido
  $t = ['t' => 0]; $t['t'] = $i + 0.5; $t[$i . ''] = 'clave numerica en texto'; p($t);
  $kk = 'k'; $w = ['k' => 'k' . $i]; $w[$kk . ''] = $w['k']; $w[$kk . ''] = 'k'; p($w);   // clave temporal, valor tomado del mismo array
  $s = 'k' . $i; $v = [$s => $s]; $v[(string) $s] = 'nuevo'; p($v, $s);   // un solo texto es clave del array, valor viejo y clave temporal
  $z = ['x' => 1]; $zr = &$z; $z['x'] = $zr; p(count($z['x'])); unset($zr);                 // contenedor por referencia asignado a si mismo
  return true;
}
for ($i = 0; $i < 4; $i++) p(casos($i));
$GLOBALS['gl'] = 1; function deGlobal() { global $gl; $x = ['g' => 1]; $x['g'] = $gl; return $x; } p(deGlobal());
// Memoria: 2.000 vueltas sin salida; la memoria que queda debe ser la misma con y sin codigo nativo.
ob_start(); for ($j = 0, $jn = (int) (getenv("IT") ?: 2000); $j < $jn; $j++) casos($j); ob_end_clean(); gc_collect_cycles(); p('memoria', memory_get_usage(), memory_get_peak_usage());
