#!/usr/bin/env python3
"""fuzz.py <semilla> <funciones> > programa.php : funciones de PHP al azar, con bucles, numeros, tablas y textos, y valores en los limites. Se ejecutan varias veces con datos distintos y se imprime todo."""
import random, sys
R = random.Random(int(sys.argv[1])); N = int(sys.argv[2]); c = R.choice
ENT = ['0', '1', '2', '3', '7', '-1', '-5', '10', '63', '64', '100', '255', '65535', '1000003', '4294967296', 'PHP_INT_MAX', 'PHP_INT_MIN', '(PHP_INT_MAX - 1)']; DEC = ['0.0', '-0.0', '0.5', '1.5', '-2.25', '1e10', '1e300', '3.0']
CLA = ['$q', '$q', '$q', '$l[$i % 5]', '$l[$j % 5]', "'x' . $i % 3", '"$j"']   # claves que a veces son texto y a veces enteros
LET = ["'a'", "'0'", "' '", "'z'", "'ab'", "''", "'7'"]
nums = ['$a', '$b', '$c', '$d', '$i', '$j']; esc = ['$a', '$b', '$c', '$d']
def e(p, puras=()):
    r = R.random()
    if p <= 0 or r < .25: return c(nums) if R.random() < .65 else c(ENT[:11] if R.random() < .85 else ENT) if R.random() < .8 else c(DEC)
    if r < .55: return f'({e(p-1, puras)} {c(["+", "-", "*", "+", "-"])} {e(p-1, puras)})'
    if r < .62: return f'({e(p-1, puras)} {c(["%", "/", "%"])} {c([str(R.randint(1, 9)), c(nums)])})'
    if r < .69: return f'((int) {e(p-1, puras)} {c(["&", "|", "^", "&"])} {c(["255", "15", "(int) " + c(nums)])})'
    if r < .73: return f'({c(["$i", "$j", "255"])} {c(["<<", ">>"])} {R.randint(0, 9)})'
    if r < .83: return f'$t[{c(["$i", "$j", "$i % 5", "$j & 7", str(R.randint(0, 8)), "$i + 1"])}]'
    if r < .87: return f'$m[{c(["$i % 3", "$j % 3", "1"])}][{c(["$i % 3", "$j % 3", "$j"])}]'
    if r < .88: return c(['$h', '$h', '$t', '$g[1]']) + f'[{c(CLA)}]'
    if r < .885: return c(["$h['uno']", "$h['dos']", "$h['uno']", "$g[1]['uno']", "$h['no']", "$g[$i % 3]['dos']"])
    if r < .90: return f'ord($s[{c(["$i % 6", "$j", "2"])}])'
    if r < .915: return c(['O::$z', 'O::$w', 'O::$v[$i % 3]', 'O::K', 'O::L[$j % 3]', '$o->m($i)', '$o->m($a)', 'O::s($j)', 'O::s($d)', '$o->r($i)', '$o->g($i)', '(empty($o->n) ? 1 : 2)', '(empty(O::$z) ? 1 : 2)', '(isset($o->t) ? 3 : 2)', 'PHP_INT_SIZE'])
    if r < .93: return c(['count($t)', 'strlen($s)', '$o->e', '$o->d', '$o->n', '$o->t[$i % 3]'])
    if r < .94: return f'{c(["min", "max"])}({e(p-1, puras)}, {e(p-1, puras)})'
    if r < .95: return f'{c(["sqrt", "abs", "floor", "sin", "round"])}({e(p-1, puras)})'
    if r < .97: return f'({cond(p-1, puras)} ? {e(p-1, puras)} : {e(p-1, puras)})'
    if puras: q, k = c(puras); return f'{q}({", ".join("(int) " + c(nums) + " & 15" if R.random() < .7 else c(["$i", "3", "$i * 0.5", "2.5", "$b"]) for _ in range(k))})'
    return f'({c(["(int)", "(float)", "-", "(bool)"])} {e(p-1, puras)})'
def cond(p, puras=()):
    r = R.random()
    if r < .55: return f'{e(p-1, puras)} {c(["<", "<=", ">", ">=", "==", "!=", "===", "!=="])} {e(p-1, puras)}'
    if r < .65: return f'$s[{c(["$i % 6", "$j", "1"])}] {c(["===", "!==", "=="])} {c(LET)}'
    if r < .66: return f'isset({c(["$h", "$t", "$g[$j]"])}[{c(CLA)}])'
    if r < .67: return c(["isset($h['dos'])", "isset($h['no'])", "isset($g[$i]['uno'])"])
    if r < .72: return f'isset($t[{c(["$i", "$j", "$i * 2"])}])'
    if r < .80 and p > 0: return f'({cond(p-1, puras)} {c(["&&", "||"])} {cond(p-1, puras)})'
    if r < .86: return f'{c(["$x", "$a"])} {c(["===", "!=="])} {c(["null", "true", "false"])}'
    if r < .90: return f'!({c(nums)})'
    return e(p-1, puras)
def ins(p, prof, puras, ind, enj=False):
    r = R.random(); t = '\t' * ind
    if r < .28: return f'{t}{c(esc)} = {e(p, puras)};\n'
    if r < .45: return f'{t}{c(esc)} {c(["+=", "-=", "*=", "+="])} {e(p-1, puras)};\n'
    if r < .52: return f'{t}{c(esc)}{c(["++", "--"])};\n'
    if r < .62: return f'{t}$t[{c(["$i", "$j", "$i % 5", "$j + 2", "$i * 2"])}] {c(["=", "=", "+=", "-="])} {e(p-1, puras)};\n'
    if r < .64: return f"{t}{c(['$h', '$h', '$g[$i % 2]', '$g[1]'])}['{c(['uno', 'dos', 'uno', 'no', 'tres'])}'] {c(['=', '+=', '+=', '-='])} {e(p-1, puras)};\n"
    if r < .66: return t + c(["$q = 'uno';", "$q = $i;", "$q = '7';", '$q = $l[$i % 5];', '$q = $l[$j % 5];', "$q = 'x' . $i % 3;", 'foreach ($h as $q => $w) $c = $c + $w;', 'foreach ($l as $w) $h[$w] = $i;', '$h[$q]++;', '++$t[$q];', '$t[$q] = $q;', '$h[$q] = $s;', 'unset($h[$q]);']) + '\n'
    if r < .675: return t + c(['$y .= $i;', '$y .= $s[$i % 6];', "$y .= 'ab';", '$y .= $s;', '$y .= $y;', '$y .= $a;', '$y .= $l[$i % 5];', '$y .= $t[$i];', '$y = $q . $i;', '$y = $i . $j . $s;', '$y = $y . $q;', '$y = $q . $y;', "$y .= '<' . $i . '>' . $s . $c;", '$z = $y; $y .= $q;', '$z = &$y;', '$q = $y;', '$q = $j . $i;', '$y .= $x;', '$t[] = $y;', '$a = $y;', '$l[1] = $i . $q;', '$y = $l[$i % 5] . $l[2];', '$q = $l[1] . 0;', '$y[$i] = $s[1];']) + '\n'
    if r < .69: return f'{t}{c(["$h", "$h", "$t", "$g[1]"])}[{c(CLA)}] {c(["=", "+=", "-="])} {e(p-1, puras)};\n'
    if r < .70: return f'{t}$t[] = {e(p-1, puras)};\n'
    if r < .72: return f'{t}$m[{c(["$i % 3", "$j % 3"])}][{c(["$j % 3", "1", "$i"])}] {c(["=", "+="])} {e(p-1, puras)};\n'
    if r < .73: return f'{t}{c(["$o->e", "$o->d", "$o->n", "$o->t[$i % 3]", "$o->t[$j]"])} {c(["=", "+=", "-="])} {e(p-1, puras)};\n'
    if r < .75: return f'{t}$x = {c(["$s[$i % 6]", "$t[$i % 4]", "null", "$t", "$i", "$s", "1.5", "$t[$j]", "$m[1]"])};\n'
    if r < .755: return t + c(['O::$z = $i;', 'O::$z += $a;', 'O::$w += $i;', 'O::$z++;', '--O::$w;', 'O::$v[$i % 4] = $a;', 'O::$v[] = $j;', 'O::$z = $s;', 'O::$w = 5;', '$z = &O::$z;']) + '\n'
    if r < .76: return f'{t}$o->n{c(["++", "--"])};\n'
    if r < .77: return t + c(["unset($t[$i]);", "$u = $t;", "$u = $t; $t[1] = 9;", "$t = [$i, $j, 3];", "$s[$i % 4] = chr(65 + $i % 20);", "$z = &$t;", "$z = &$a;", "$u = $h;", "unset($h['uno']);", "$z = &$h['dos'];", "$g[1] = $h;", "$a = $x;", "$u = $o; $u->n = $i;"]) + '\n'
    if r < .91 or prof <= 0:
        b = ''.join(ins(p, prof-1, puras, ind+1, enj) for _ in range(R.randint(1, 2))); el = f'{t}}} else {{\n{ins(p, prof-1, puras, ind+1, enj)}' if R.random() < .4 else ''
        s = c(['', '', '', '\t' * (ind+1) + 'continue;\n', '\t' * (ind+1) + 'break;\n']); return f'{t}if ({cond(p, puras)}) {{\n{b}{s}{el}{t}}}\n'
    if r < .96 and not enj: return f'{t}for ($j = 0; $j < {R.randint(2, 6)}; $j++) {{\n' + ''.join(ins(p, prof-1, puras, ind+1, True) for _ in range(R.randint(1, 3))) + f'{t}}}\n'
    return f'{t}foreach ($t as $k => $w) {{ $c = $c + $w; if ($k > 6) break; }}\n'
print('<?php' + (' namespace Uno;' if int(sys.argv[1]) % 3 == 0 else '') + '''
ini_set('precision', 17); ini_set('serialize_precision', 17); $avisos = 0; set_error_handler(function ($n, $m, $f, $l) { global $avisos; if ($avisos++ < 40) echo "[$l $m]"; return true; });
class O { public int $e = 3; public float $d = 0.5; public $n = 1; public $t = [1, 2, 3]; public static $z = 1; public static int $w = 2; public static $v = [1, 2, 3]; const K = 4; const L = [5, 6.5, 7]; function m($x) { return $x * 2 + 1; } static function s($x) { return $x - 1; } function r($x) { return $x > 0 ? $this->r($x - 1) + 1 : 0; } function g($x) { return $this->n + $x; } }''')
puras = []
for q in range(max(1, N // 4)):
    k = R.randint(1, 3); par = ['$a', '$b', '$c'][:k]; g = nums; nums = par; x = lambda: c(par) if R.random() < .6 else c(ENT[:10])
    def s(p): return x() if p <= 0 or R.random() < .3 else f'({s(p-1)} {c(["+", "-", "*", "%"]) } {s(p-1)})' if R.random() < .8 else f'({s(p-1)} {c(["<", "==", ">"])} {s(p-1)} ? {s(p-1)} : {s(p-1)})'
    rec = f'p{q}({", ".join(["$a - 1"] + [s(1) for _ in par[1:]])})'; ty = c(['int', 'float', 'int', '', '', '']); ret = c([': int', ': float', '', ': int'])
    print(f'function p{q}({", ".join((ty if v != "$a" or not ty else "int") + " " + v for v in par)}){ret} {{ if ($a <= 0) return {s(1)}; {"for ($i = 0; $i < 3; $i++) $a = " + s(2) + "; return " + s(2) if R.random() < .3 else "return " + rec + c([" + ", " - ", " * "]) + s(1)}; }}'); nums = g; puras.append((f'p{q}', k))
for q in range(N):
    ti = c(['', 'int ', '', 'float ']); w = R.random() < .3
    print(f'function f{q}({ti}$a, $b, array $t, $s, $o) {{\n\t$c = {c(["0", "1", "0.0", "null", "$b"])}; $d = {c(["1", "0.5", "$a", "100"])}; $j = 0; $x = null; $y = \'\'; $m = [[1, 2, 3], [4, 5, 6], [7, 8.5, 9]]; $h = [\'uno\' => 1, \'dos\' => {c(ENT + DEC)}]; $q = {c([chr(39) + "uno" + chr(39), "1", chr(39) + "7" + chr(39)])}; $l = [\'uno\', 2, \'dos\', \'x1\', \'3\']; $g = [$h, [\'uno\' => 7, \'dos\' => 1.5], [\'uno\' => \'x\', \'dos\' => 4]];\n\tfor ($i = 0; $i < {R.randint(3, 12)}; $i++) {{\n' + ''.join(ins(2, 2, puras, 2) for _ in range(R.randint(2, 6))) + '\t}\n\treturn [$a, $b, $c, $d, $i, $j, $x, $t, $m, $s, $h, $g, $q, $y, $l];\n}')
print('''$datos = [[1, 2, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], 'hola a todos'], [5, 0.5, [1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5], '0a z7b'], [PHP_INT_MAX, -3, [3, 1, 2], 'aaaaaaaa'], [-7, 7, [1, 'x', null, 2.5, '8', true], ''], [0, 1e300, [], "\\xff\\0a"], [2, 3, [2 => 5, 0 => 1, 'k' => 3], 'zz z z z']];''')
print(f'for ($v = 0; $v < 3; $v++) foreach ($datos as $n => [$a, $b, $t, $s]) for ($fn = 0; $fn < {N}; $fn++) {{ $avisos = 0; $o = new O; O::$w = 2; if ($n == 3) O::$z = 1; echo "f$fn $n $v "; try {{ $r = (__NAMESPACE__ . "\\\\f$fn")($a, $b, $t, $s, $o); echo md5(serialize($r)), " ", substr(json_encode([$r, $o, O::$z, O::$w, O::$v], 512 | 4) ?: "", 0, 300), "\\n"; }} catch (\\Throwable $e) {{ echo get_class($e), $e->getMessage(), $e->getLine(), json_encode($o), "\\n"; }} }} echo json_encode($datos, 512 | 4);')
# y un bucle suelto al final del archivo, que mira una funcion de cierre
print('''register_shutdown_function(function () { $r = []; foreach (['a', 'b', 'c', 'd', 'i', 'j', 'x', 't', 'm', 's', 'h', 'o', 'y', 'q'] as $k) $r[$k] = $GLOBALS[$k] ?? null; echo json_encode($r, 512 | 4), md5(serialize($r)); });
$avisos = 0; $a = 3; $b = 2; $t = [1, 2, 3, 4.5, 5, 6, 7, 8]; $s = 'hola 07a'; $o = new O; $c = 0; $d = 1.5; $j = 0; $x = null; $y = ''; $m = [[1, 2, 3], [4, 5, 6], [7, 8.5, 9]]; $h = ['uno' => 1, 'dos' => 2]; $g = [$h, ['uno' => 7, 'dos' => 1.5], ['uno' => 'x', 'dos' => 4]]; $q = 'dos'; $l = ['uno', 2, 'dos', 'x1', '3'];''')
print('for ($i = 0; $i < 9; $i++) {\n' + ''.join(ins(2, 2, puras, 1) for _ in range(R.randint(2, 5))) + '}')
