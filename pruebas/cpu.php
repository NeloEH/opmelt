<?php
function t($n,$f){ $b=1e9; for($i=0;$i<3;$i++){ $t=hrtime(true); $r=$f(); $b=min($b,(hrtime(true)-$t)/1e6);} fprintf(STDERR, "%-10s %8.1f ms\n",$n,$b); echo $n, ' ', $r, "\n"; }
function fib($n){ return $n<2?$n:fib($n-1)+fib($n-2); }
class P{ private $v=0; function add($x){ $this->v+=$x; return $this; } function get(){ return $this->v; } }
class Nodo { public ?Nodo $sig = null; public function __construct(public readonly string $clave, protected array $datos = []) {} public function dato(string $k): mixed { return $this->datos[$k] ?? null; } }
t('bucle',function(){ $s=0; for($i=0;$i<5000000;$i++){ $s=($s+$i*3)%1000003; } return $s; });
t('funciones',fn()=>fib(29));
t('objetos',function(){ $p=new P; for($i=0;$i<1000000;$i++) $p->add($i); return $p->get(); });
t('arrays',function(){ $a=[]; for($i=0;$i<400000;$i++) $a["k".($i%5000)][]=$i; ksort($a); $s=0; foreach($a as $k=>$v) $s+=count($v)*strlen($k); return $s; });
t('textos',function(){ $s=''; for($i=0;$i<300000;$i++) $s.=str_replace('a','b',"palabra $i "); return md5($s); });
t('regex',function(){ $n=0; for($i=0;$i<200000;$i++) $n+=preg_match('/(\d+)-(\w+)/',"x $i-abc"); return $n; });
t('lista',function(){ $c=null; for($i=0;$i<200000;$i++){ $n=new Nodo("c$i",['a'=>$i,'b'=>[$i]]); $n->sig=$c; $c=$n; if($i%100==0)$c=null; } $s=0; for($i=0;$i<500000;$i++) $s+=$n->dato('a')+count($n->dato('b')); return $s; });
t('recorrer',function(){ $a=range(1,1000); $b=[]; foreach($a as $x) $b["c$x"]=['id'=>$x,'n'=>"n$x"]; $s=0; for($i=0;$i<300;$i++) foreach($b as $k=>$v){ if(isset($v['id'])&&$v['id']%2===0&&$k!=='c10') $s+=$v['id']; } return $s; });
if (function_exists("nativo_info")) fprintf(STDERR, "%s\n", json_encode(nativo_info()));
