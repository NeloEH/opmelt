#!/usr/bin/env python3
# clases.py <semilla> : un programa al azar con clases (herencia, self:: y static::, un trait, propiedades con tipo y estaticas, constantes, referencias a tablas), que imprime lo que calcula.
import random, sys
R = random.Random(int(sys.argv[1]))
KEYS=["$i","$i % 3","'x'","'7'","$k","'k' . $i % 2","$i . ''","$j","-1","$k2"]
def num(d=0):
    c=R.randrange(24 if d<3 else 7)
    if c<7: return R.choice(["$i","$j","$n","$d","1","2.5","3","-1","$t","0","7"] if R.random() < .85 else ["$this->rl($i % 3)","$this->re()","self::rn()","self::rg($i % 2)","rf($t)"])
    if c<10: return f"({num(d+1)} {R.choice(['+','-','*'])} {num(d+1)})"
    if c==10: return f"($i % {R.randint(2,5)})"
    if c==11: return f"({arr()}[{key()}] ?? {num(d+1)})"
    if c==12: return f"count({R.choice(['$a','$b','$this->l','self::$g'])})"
    if c==13: return R.choice(["$this->e","$this->d","$this->x","self::$n","self::$f","static::$n"])
    if c==14: return f"self::p1({num(d+1)})"
    if c==15: return f"$this->p2({num(d+1)}, {num(d+1)})"
    if c==16: return f"f1({num(d+1)})"
    if c==17: return f"f2({num(d+1)}, {num(d+1)})"
    if c==18: return R.choice(["self::K","static::K","GK","self::T['x']","self::T[$i % 2]"])
    if c==19: return f"(isset({arr()}[{key()}]) ? {num(d+1)} : {num(d+1)})"
    if c==20: return f"strlen({R.choice(['$s','$k','$this->s'])})"
    if c==21: return f"({cond(d+1)} ? {num(d+1)} : {num(d+1)})"
    if c==22: return f"{arr()}[{key()}]"
    return R.choice(["$j++","++$j","$this->e++","--self::$n","$a[1]++" ])
def key(): return R.choice(KEYS)
def arr(): return R.choice(["$a","$b","$this->l","self::$g","$r"])
def cond(d=0):
    c=R.randrange(8)
    if c<4: return f"{num(d+1)} {R.choice(['<','<=','==','===','!=','>'])} {num(d+1)}"
    if c==4: return f"isset({arr()}[{key()}])"
    if c==5: return f"empty({R.choice(['$this->e','self::$n','$s','self::$o'])})"
    if c==6: return f"$k === " + R.choice(['"k1"', '"x"', '"7"'])
    return f"!({num(d+1)})"
def txt(): return R.choice(["$s","$k","'z'","$i","'ab'","$this->s","$j","$k2",f"({num(2)})"])
def st(d=0):
    c=R.randrange(24)
    if c<4: return f"$t += {num()};"
    if c==4: return f"{R.choice(['$d','$j','$t','$n2'])} = {num()};"
    if c<8: return f"{arr()}[{key()}] = {num()};"
    if c<10: return f"{arr()}[{key()}] += {num()};"
    if c==10: return f"{arr()}[] = {num()};"
    if c==11: return f"$s .= {txt()};"
    if c==12: return f"$k = " + R.choice(['"k"', '$i', '"x"', '$s', '$k']) + f" . {txt()}; if (strlen($k) > 6) $k = 'x';"
    if c==13: return f"$k2 = " + R.choice(['$i', '"x"', '"7"', '$k', '$j']) + ";"
    if c==14: return R.choice([f"$this->e = (int) ({num()});",f"$this->d += {num()};",f"$this->x = {num()};",f"self::$n = {num()};",f"self::$f = {num()};","$this->s .= $i;","self::$o = null;","self::$o = $i;"])
    if c==15: return R.choice(["$b = $a;","$a = $b;","$this->l = $a;","$b = self::$g;","$r = &$b;","unset($r); $r = [1, 2];","self::$g = $b;","unset($a[$i]);","$r = &self::$g;","$r = &$this->l;","$x = $a; $x[0] = 1;"])
    if c==16: return f"$m[$i % 3][{key()}] = {num()};"
    if c==17: return f"$t += $m[$i % 3][{key()}] ?? 1;"
    if c==18 and d<2: return f"foreach ({arr()} as {R.choice(['$q','$kk => $q','$q'])}) {{ $t += $q; {st(d+2)} }}"
    if c==19 and d<2: return f"for ($w = 0; $w < 3; $w++) {{ {st(d+2)} {st(d+2)} }}"
    if c in(20,21): return f"if ({cond()}) {{ {st(d+1)} }} else {{ {st(d+1)} }}"
    if c==22: return "if (count($a) > 40) $a = [1, 2]; if (count($b) > 40) $b = []; if (strlen($s) > 60) $s = 'q';"
    return f"$t = $t + {num()};"
out="""<?php
set_error_handler(function ($n, $m) { static $c = 0; if ($c++ < 60) echo "[$m]"; return true; }); ini_set('precision', 17); ini_set('serialize_precision', 17);
const GK = 3; function &rf($v) { $z = $v; return $z; } function f1($x) { return $x > 5 ? f1($x - 3) + 1 : $x * 2; } function f2($a, $b) { $s = $a; for ($i = 0; $i < 3; $i++) $s = $s + $b * $i; return $s; }
trait T { private static function p1($x) { return $x + 1; } } 
class P { const K = 5; const T = ['x' => 2, 0 => 1, 1 => 4.5]; public static $n = 1; public static float $f = 1.5; public static ?int $o = null; public static $g = [1, 2, 'x' => 3]; public int $e = 1; public float $d = 0.5; public $x = 1; public $l = [1, 2, 3]; public string $s = 'a'; use T; function &rl($i) { return $this->l[$i]; } function &re() { return $this->e; } static function &rn() { return self::$n; } static function &rg($i) { return self::$g[$i]; } function p2($a, $b) { return $a - $b; }
"""
fs=[]
for k in range(12):
    body=' '.join(st() for _ in range(R.randint(3,8)))
    fs.append(f"function v{k}($n, $d, $a, $b) {{ $t = 0; $j = 1; $s = ''; $k = 'x'; $k2 = 0; $r = [1, 2]; $m = [[1], ['x' => 2], []]; $n2 = 0; $x = 0;\n for ($i = 0; $i < 9; $i++) {{ {body}\n if (abs(is_numeric($t) ? $t : 0) > 1e12) $t = 1; if (abs($j) > 1e9) $j = 1; }}\n return [$t, $j, $s, $k, $k2, $r, $m, $a, $b, $d, $n2, $x, $this, self::$n, self::$f, self::$g, self::$o]; }}\n")
out+=''.join(fs)+"}\nclass H extends P { const K = 6; public static $n = 9; function p2($a, $b) { return $a + $b * 2; } }\n"
out+="""$as = [[1, 2, 3], ['x' => 1, 7 => 2], [1.5, 2], [], range(0, 12)];
for ($v = 0; $v < 6; $v++) for ($f = 0; $f < 12; $f++) { $o = $v % 3 == 2 ? new H : new P; $m = "v$f"; try { $z = $o->$m([3, 2.5, 5][$v % 3], [0.5, 2, 1][$v % 3], $as[$v % 5], $as[($v * 2 + 1) % 5]); $y = md5(serialize($z)); echo "$v $f $y ", substr(json_encode($z[0]), 0, 60), "\\n"; } catch (Throwable $e) { echo "$v $f ", get_class($e), ' ', $e->getMessage(), "\\n"; } unset($z, $o); P::$n = 1; H::$n = 9; P::$f = 1.5; P::$g = [1, 2, 'x' => 3]; P::$o = null; }
"""
sys.stdout.write(out)
