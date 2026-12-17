<?php
/* Llamadas a funciones cortas: resultado, avisos, trazas, destructores y candidatos del recolector deben ser los de PHP. */
const UNA = 'constante'; define('TABLA', ['a' => 1, 'b' => ['c' => 2]]);
class Base { const NOM = 'base'; protected $d = ['x' => 1, 'cero' => 0, 'nulo' => null, 7 => 'siete', 'sub' => ['y' => 2]]; public ?Base $sig = null; public $t = 'texto'; public int $n = 3; private static $s = 5; public float $f = 1.5; public $sin;
  function dato($k) { return $this->d[$k] ?? null; } function duro($k) { return $this->d[$k]; } function hay($k) { return isset($this->d[$k]); } function vacio($k) { return empty($this->d[$k]); }
  function sig() { return $this->sig; } function nom() { return static::NOM; } function nomB() { return self::NOM; } function t() { return $this->t; } function sinDef() { return $this->sin; }
  function ent(): int { return $this->n; } function malo(): int { return $this->t; } function yo() { return $this; } function cuantos() { return count($this->d); } function es($o) { return $o instanceof Base; }
  function dosVeces($k) { return $this->dato($k); } function tres($k) { return $this->dosVeces($k); } function cuatro($k) { return $this->tres($k); } function cinco($k) { return $this->cuatro($k); } function largo(string $s, int $m = 4) { return strlen($s) > $m; }
  function elige($a, $b = 'defecto') { return $a ? $a : $b; } static function est($a) { return $a === UNA; } function cte() { return TABLA; } function suma($a, $b) { return $a + $b; } function menor($a, $b) { return $a < $b; }
  function mas($a) { return $this->n + ($this->menor($a, 2) ? $this->suma($a, 1) : $a); } function tipo(array|string $x) { return is_array($x); } function quita() { unset($this->t); unset($this->n); } private function priv() { return 'base'; } function llamaPriv() { return $this->priv(); } }
class Hija extends Base { const NOM = 'hija'; private function priv() { return 'hija'; } function t() { return 'de la hija'; } }
class Magica { private $oculto = 1; function __get($n) { echo "[get $n]"; return "m$n"; } function __isset($n) { echo "[isset $n]"; return true; } function x() { return $this->inventada; } function h() { return isset($this->inventada); } }
class Gancho { public string $h { get { echo '[gancho]'; return 'g' . $this->h; } } function __construct() { $this->h = 'v'; } function h() { return $this->h; } }
class Dest { public $v; function __construct(public string $k) {} function k() { return $this->k; } function yo() { return $this; } function __destruct() { echo "~{$this->k} "; } }
class Lanza { public $v = 3; function v() { return $this->v; } function __destruct() { throw new Exception('destructor lanza'); } }
function fabrica($k) { return new Dest($k); } function lanza() { return new Lanza; } function id($x) { return $x; } function &refe(&$x) { return $x; } function porRef(&$x) { return $x; } function nada() { return null; } #[NoDiscard] function usame() { return 4; }
set_error_handler(function ($n, $m, $f, $l) { echo "[$m:$l]"; return true; });
function p(...$x) { foreach ($x as $v) echo is_object($v) ? get_class($v) : json_encode($v), ' '; echo "\n"; }
function prueba(Base $o) {
  for ($i = 0; $i < 3; $i++) {
    foreach (['x', 'cero', 'nulo', 7, '7', 'no', 1.5, null, true] as $k) p($o->dato($k), $o->hay($k), $o->vacio($k), $o->dosVeces($k), $o->cinco($k));
    p($o->duro('x'), $o->duro('falta'), $o->sig(), $o->nom(), $o->nomB(), $o->t(), $o->sinDef(), $o->ent(), $o->cuantos(), $o->es($o), $o->es(1), $o->es(new ArrayObject), $o->llamaPriv());
    p($o->largo('hola'), $o->largo('adios'), $o->largo('ab', 1), $o->elige(0), $o->elige('si'), $o->elige('', 'otro'), Base::est('constante'), Base::est(2), $o->cte(), $o->suma(1, 2), $o->suma(1.5, 2.5), $o->suma(PHP_INT_MAX, 1), $o->suma('3', 4), $o->menor(1, 2.5), $o->menor('a', 'b'), $o->mas(1), $o->mas(5), $o->tipo([]), $o->tipo('x'));
    try { p($o->malo()); } catch (TypeError $e) { p($e->getMessage(), $e->getLine(), count($e->getTrace())); } try { p($o->suma([], 1)); } catch (Error $e) { p($e->getMessage(), $e->getTrace()[0]['function'], $e->getTrace()[0]['line']); }
    try { p($o->largo([])); } catch (TypeError $e) { p($e->getMessage()); } try { p($o->elige()); } catch (Error $e) { p($e->getMessage()); } p($o->largo(123), $sinDefinir ?? 'nd', @$o->elige($noExiste));
  }
}
$o = new Hija; $o->sig = new Base; $o->sig->sig = $o; prueba($o); prueba($o->sig); $r = &$o->t; $r = 'por referencia'; $x = $o->sig->t(); p($o->t, $x); $o->sig->t = &$r; $y = $o->sig->t(); $y .= '!'; p($o->sig->t(), $y); $o->sig->quita();
function roto($o) { for ($i = 0; $i < 2; $i++) { try { p($o->t()); p($o->ent()); } catch (Error $e) { p($e->getMessage()); } } } roto($o->sig);
function varios() { $m = new Magica; $g = new Gancho; for ($i = 0; $i < 3; $i++) { p($m->x(), $m->h(), $g->h()); p(fabrica("a$i")->k(), id("t$i"), id(fabrica("b$i"))->k()); fabrica("c$i")->k(); $d = new Dest("d$i"); $e = $d->yo(); $d = null; echo '|'; $e = $e->yo()->yo(); $e = null; echo "\n"; id([fabrica("e$i")]); p(id(fabrica("f$i"))->yo()->k());
  try { $z = lanza()->v(); echo 'no llega'; } catch (Exception $q) { p($q->getMessage(), $q->getLine(), $z ?? 'sin z'); } $w = [1]; $u = porRef($w); $u[] = 2; $v = &refe($w); $v[] = 3; p($w, $u, nada(), usame()); usame(); } } varios();
function copia($o) { $a = $o->dato('sub'); $a['y'] = 99; $b = $o->dato('sub'); return [$a, $b]; } for ($i = 0; $i < 3; $i++) p(copia($o)); function sinMarco() { return id(func_num_args()) . count(debug_backtrace()); } p(sinMarco(1, 2)); p(sinMarco(1, 2));
function recur($n) { return $n ? recur($n - 1) : 'fin'; } for ($i = 0; $i < 3; $i++) p(recur(20)); gc_collect_cycles();
/* Candidatos del recolector: los mismos que en PHP (hallado en la revision del codigo). */
class Ciclo { public $c; public $a = [1]; function __construct() { $this->a[] = $this; } function uno($x) { return 1; } function con($x) { return $this->uno($x); } function a0() { return $this->a[0]; } function yo2() { return $this->c->a0(); } }
function hoja1($x) { return 1; } function raices($o) { gc_collect_cycles(); hoja1($o); $n[] = gc_status()['roots']; $o->uno(3); $n[] = gc_status()['roots']; $o->con($o->a); $n[] = gc_status()['roots']; gc_collect_cycles(); $o->a0(); $n[] = gc_status()['roots']; gc_collect_cycles(); $o->yo2(); $n[] = gc_status()['roots']; return $n; }
$q = new Ciclo; $q->c = new Ciclo; for ($i = 0; $i < 3; $i++) p(raices($q));
echo "FIN\n";
