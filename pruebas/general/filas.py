#!/usr/bin/env python3
"""filas.py <semilla> [funciones] > programa.php : funciones al azar que mueven filas, textos, objetos con destructor y referencias dentro de bucles. Imprime los resultados, los avisos y el orden en que se destruyen los objetos."""
import random, sys
R = random.Random(int(sys.argv[1])); N = int(sys.argv[2]) if len(sys.argv) > 2 else 16; c = R.choice
VA = ['$a', '$b', '$f', '$x', '$y', '$z']          # variables con cualquier cosa
TA = ['$t', '$u', '$m', '$t', '$u', '$o->l', '$g[0]']  # tablas
CL = ['$i', '$i % 3', '$j', '0', '1', "'x'", "'k'", '$k', '$k', '"$i"', "'n' . $i % 2", '-1', '$i + 1', "'7'"]
def val(p=2):
    r = R.random()
    if r < .30: return c(VA)
    if r < .40: return c(['$i', '$j', '$n', '$k', '$s', '$i * 2', '$n + 1', '$i % 4'])
    if r < .50: return c(['1', "'a'", "'texto'", 'null', 'true', 'false', '2.5', "''", '[]', "[1, 'dos']", "'9'", "['x' => 1, 'k' => [2]]", '0'])
    if r < .64: return f'{c(TA)}[{c(CL)}]' + ('' if R.random() < .7 else f'[{c(CL)}]')
    if r < .70: return f'({c(TA)}[{c(CL)}]' + ('' if R.random() < .5 else f'[{c(CL)}]') + f' ?? {val(p-1) if p > 0 else "null"})'
    if r < .75: return c(["$s[$i % 3]", "$s[$j]", "$s[-1]", "'abcdef'[$i % 6]", "[4, 'b', [6]][$i % 3]", 'KL[$i % 3]', 'KL[2]', "D::T['x']"])
    if r < .80: return c(['$o->x', '$o->sig', '$o->s', '$o->n', '$o->sig->x ?? 0', '$this_', '$o->l', 'D::$z', 'D::$w'])
    if p <= 0: return c(VA)
    if r < .87: return '[' + ', '.join((f'{c(CL)} => ' if R.random() < .3 else '') + val(p-1) for _ in range(R.randint(1, 4))) + ']'
    if r < .90: return f'new D({c(["$i", "$j + 100", chr(39) + "q" + chr(39)])})'
    if r < .94: return txt(p-1)
    if r < .97: return f'({cond(p-1)} ? {val(p-1)} : {val(p-1)})'
    return c([f'h({val(p-1)}, {val(p-1)})', f'h2({val(p-1)})', f'count({c(TA)})', f'hr({c(VA + ["$t", "$n", "$u[0]", "$o->x"])})', 'hr($n) + 1', '$t[hr($i)]', '($n++)', f'({val(p-1)} ?: {val(p-1)})'])
def tx(): return c(['$s', '$i', '$k', '$n', '$s[$i % 3]', "'z'", "'mm'", 't($a)', 't($f)', 't($x)', 't($y)'])
def txt(p): r = R.random(); return f'({tx()} . {tx()})' if r < .4 else '"' + ''.join(c(['a', ',', '{$i}', '$s', '$k', '-', '$n']) for _ in range(R.randint(2, 6))) + '"'
def cond(p=1):
    r = R.random()
    if r < .25: return f'{c(VA)} {c(["===", "!=="])} {c(["null", chr(39)*2, chr(39)+"a"+chr(39), chr(39)+"texto"+chr(39), "1", "true", "false", "$i", "$k", "$s"])}'
    if r < .35: return f'{val(0)} === {val(0)}'
    if r < .45: return f'isset({c(TA)}[{c(CL)}]' + ('' if R.random() < .5 else f'[{c(CL)}]') + ')'
    if r < .48: return f'array_key_exists({c(["$i", "$k", chr(39)+"x"+chr(39), "$j", "0"])}, {c(["$t", "$u", "$o->l", "$m"])})'
    if r < .50: return f'empty({c(TA)}[{c(CL)}])'
    if r < .52: return f'{c(["isset", "empty", "!empty"])}({c(TA)}[{c(CL)}]->{c(["x", "sig", "n", "l"])})'
    if r < .62: return f'is_{c(["int", "string", "array", "null", "object", "bool"])}({c(VA)})'
    if r < .72: return c(VA + ['$t', '$s', '$n']) if R.random() < .6 else '!' + c(VA)
    if r < .80: return f'$s[{c(["$i % 3", "$j", "0"])}] {c(["<", ">=", "===", "<=", ">", "=="])} {c([chr(39)+"a"+chr(39), chr(39)+"m"+chr(39), chr(39)+"5"+chr(39)])}'
    if r < .86: return f't({c(VA)}) == {c([chr(39)+"a"+chr(39), chr(39)+"9"+chr(39), "$s", "$k"])}'
    if r < .93: return c(['$i % 2', '$i > 2', '$n < 9', '$i === $j', 'isset($a)', 'isset($f)', '$o->sig', '$o->x === null'])
    return f'{cond(p-1)} {c(["&&", "||"])} {cond(p-1)}' if p > 0 else '$i & 1'
def st(d, ind, ex=()):
    t = '\t' * ind; r = R.random(); L = lambda x: t + x + '\n'
    if r < .22: return L(f'{c(VA)} = {val()};')
    if r < .30: return L(f'{c(TA)}[{c(CL)}] = {val()};')
    if r < .36: return L(f'{c(TA)}[] = {val()};')
    if r < .39: return L(f'{c(["$t", "$u", "$m"])}[{c(CL)}][{c(["", c(CL)])}] = {val()};')
    if r < .43: v = c(['$a', '$b', '$x', '$y']); return L(c([f'[$a, $b] = {c(VA + ["$t[$i]", "h2($i)", "[$b, $a]"])};', f"['x' => $x, 'k' => $y] = {c(TA)};", f'[, $z] = {c(VA)};', f'[$x, [$y]] = [{val(1)}, [{val(1)}]];']))
    if r < .49: return L(c([f'$s .= {tx()};', f'$s = {txt(1)};', f'$k = {tx()};', "$k = 'k';", '$k = $i;', "$s = 'abc';", f'$s = $s . {tx()};', f'$s = {tx()} . $s;', '$q = $s; $s .= $q;']))
    if r < .55: return L(c([f'$o->x = {val()};', f'$o->sig = {c(["null", "new D($i)", "$o->sig", "$o2"])};', f'$o->s = {c(["null", "$s", txt(1), "$k"])};', '$o->n++;', f'$o->l[] = {val()};', f'$o->l = {c(["$t", "$u", "[]", "[1, $a]"])};', '$o = new D($i + 50);', '$o2 = $o;', f'D::$z = {val()};', 'D::$w = $t;', f'D::$w[] = {val()};', '$o->x = $o;', '$o2 = null;']))
    if r < .60: return L(c(['$t = $u;', '$u = $t;', '$m = [$t, $u];', '$t = [];', '$u = [[1, 2], [3, 4], "x" => "y"];', '$g[0] = $t;', '$t[$k] = $t;', "$t['x']['k'] = $t;", '$u[0][1] = $u;', "$o->l['x'] = $o->l;", '$o->l[1][] = $o->l;', '$u[$i] = $t;', '$t[] = $g[0];', '$t[0] = $g[0];', '$u[] = $m[0];', '$u[$i] = $g[0];', '$t = [$i, 3]; $t[] = $g[0];', '$t = [$i, 3]; $t[0] = $g[0];', '$x = isset($t[$i]->x) ? 1 : 2; unset($t[$i]);', '$t[$i] = new D($i); if (isset($t[$i]->x)) $n++; unset($t[$i]);', '$u[0] = new D($j); if (empty($u[0]->sig)) $n++; unset($u[0]);', "$m[0]['k'] = $m;", '$g = [$t, 5];', '$x = $t;', '$t = $m;', 'unset($t[$i]);', "unset($u['x']);", 'unset($t[$k]);', 'unset($m[$j]);', 'unset($o->l[$i]);', "unset($o->l['x'], $t['k']);", 'unset($m[0][$i]);', 'unset($a);', '$a = $b = null;', 'if (count($t) > 12) $t = [1, [2], "k" => "v"];']))
    if r < .635: return L(c(['$r1 = &$a;', '$r1 = &$t;', '$r1 = &$u[0];', '$r1 = &$s;', '$r1 = &$f;', 'unset($r1);', 'unset($r1);', '$r1 = [1, 2];', '$r1 = $i;', '$t[1] = &$r1;', '$r1 = &$o->l;', '$g = [&$t, 5];', '$g = [&$t, &$a];', '$g[0] = &$u;', '$m = [&$a, &$t];', '$m[0] = &$u;', '$u[1] = &$a;', '$r1 = &$g[0];']))
    if r < .66: return L(f'$n += {c(["count($t)", "strlen($s)", "is_array($f) ? count($f) : 1", "$i", "$t[$i] === null ? 1 : 2"])};')
    if r < .70: return L(f'h({val()}, {val()});')
    if r < .84 and d > 0:
        e = f'{t}}} else {{\n{st(d-1, ind+1, ex)}' if R.random() < .4 else ''; s = c(['', '', '', '', 'continue;', 'break;', 'continue 2;' if ex else ''])
        return f'{t}if ({cond()}) {{\n{st(d-1, ind+1, ex)}' + (f'{t}\t{s}\n' if s else '') + f'{e}{t}}}\n'
    if r < .88 and d > 0:
        cs = R.sample(["'a'", "'b'", "'texto'", "'hola'", "'9'", "''", "'dos'"], 6) if R.random() < .6 else R.sample(['0', '1', '2', '3', '5', '9', '-1'], 6)
        v = c(['$a', '$f', '$x', '$k', '$s[$i % 3]', '$i % 6', '$n', '$y'])
        if R.random() < .3: return L(f'$z = match ({v}) {{ {cs[0]}, {cs[1]} => {val(1)}, {cs[2]} => {val(1)}, {cs[3]} => 3, {cs[4]} => $i, {cs[5]} => {val(0)}, default => {val(1)} }};')
        return f'{t}switch ({v}) {{\n' + ''.join(f'{t}\tcase {x}:\n{st(d-1, ind+2, ex)}' + (f'{t}\t\tbreak;\n' if R.random() < .7 else '') for x in cs) + (f'{t}\tdefault:\n{st(d-1, ind+2, ex)}' if R.random() < .5 else '') + f'{t}}}\n'
    if d > 0 and len(ex) < 2:
        if '$f' in ex: v = c(['$z', '$y']); 
        else: v = '$f'
        if v in ex: return L(f'$b = {val()};')
        src = c(TA + ['[$a, $b, $i]', 'h2($a)', '$g', '[[1, 2], [$a, $b]]', '(is_array($f) ? $f : [$f])', '(array) $x', '[$t, $u]']); cab = f'foreach ({src} as ' + ('$k => ' if R.random() < .4 else '') + (v if R.random() < .75 else c(['[$a, $b]', '[$a, [$b]]', '[$x, $y]', '[, $a]'])) + ')'
        return f'{t}{cab} {{\n{t}\tif (++$vu > 60) break; if (strlen($s) > 200) $s = "abc";\n' + ''.join(st(d-1, ind+1, ex + (v,)) for _ in range(R.randint(1, 4))) + f'{t}}}\n'
    return L(f'$z = {val()};')
print('''<?php
ini_set('precision', 17); ini_set('serialize_precision', 17); $avisos = 0; $visto = '';
set_error_handler(function ($n, $m, $f, $l) { global $avisos; if ($avisos++ < 60) echo "[$l $m]"; return true; });
const KL = ['uno', 2, ['tres', 3]];
class D { const T = ['x' => ['c', 1]]; public $x; public $sig = null; public ?string $s = null; public int $n = 0; public array $l = [1, [2, 'b'], 'x' => 'l']; public static $z = null; public static array $w = [1]; function __construct($x) { $this->x = $x; } function __destruct() { global $visto; $visto .= 'x' . (is_scalar($this->x) ? $this->x : '?') . '.'; } }
function h($a, $b) { return is_array($a) ? [$b] : [$a, $b]; } function &hr(&$v) { return $v; } function h2($a) { return ['x' => $a, 'k' => [$a, 1], 5]; } function t($v) { return is_scalar($v) || $v === null ? (string) $v : gettype($v); }
function pesa($v, $p = 0) { static $nodos = 0; if (!$p) $nodos = 0; if (is_array($v) && $p < 12) foreach ($v as $x) { if (++$nodos > 200) break; pesa($x, $p + 1); } return $nodos; }
function plano($v, $p = 0) { static $nodos = 0; if (!$p) $nodos = 0; if ($p > 4 || ++$nodos > 4000) return '*'; if ($v instanceof D) return ['D', plano($v->x, $p + 1), plano($v->sig, $p + 1), $v->s, $v->n, plano($v->l, $p + 1)]; if (is_array($v)) { $r = []; foreach ($v as $k => $x) $r[$k] = plano($x, $p + 1); return $r; } return $v; }''')
for q in range(N):
    print(f'function f{q}($a, $b, array $t, $s, $o) {{\n\t$f = $x = $y = $z = null; $u = [[1, 2], [3, 4], "x" => "y"]; $m = [$t, [5]]; $g = [$t, 1]; $k = "k"; $j = 1; $n = 0; $vu = 0; $o2 = null;\n\tfor ($i = 0; $i < {R.randint(4, 9)}; $i++) {{\n\t\tif (strlen($s) > 80) $s = "abc"; if (pesa($t) > 200) $t = [1, 2]; if (pesa($m) > 200) $m = [1]; if (pesa($u) > 200) $u = [[3]]; if (pesa($o->l) > 200) $o->l = [[4]]; $vu = 0;\n' + ''.join(st(3, 2) for _ in range(R.randint(3, 8))) + '\t}\n\treturn [$a, $b, $f, $x, $y, $z, $t, $u, $m, $g, $s, $k, $n, $o, $o2];\n}')
print(f'''$datos = [[1, 'b', [1, [2, 3], 'x' => ['q' => 1], 'k' => null], 'hola'], [[1, 2], null, ['a', 'b', 'c'], 'a5z'], ['z', 2.5, [[1, [2]], [3, [4]], [5, [6]]], 'mundo'], [null, [], [], 'xyz']];
for ($v = 0; $v < 6; $v++) foreach ($datos as $nd => [$da, $db, $dt, $ds]) for ($fn = 0; $fn < {N}; $fn++) {{ $avisos = 0; $visto = ''; D::$z = null; D::$w = [1]; echo "f$fn $nd $v "; try {{ $r = ("f$fn")($da, $db, $dt, $ds, new D('o')); $p = plano($r); $p[] = plano([D::$z, D::$w]); echo md5(serialize($p)), ' ', substr(json_encode($p, 512 | 4 | 256) ?: '', 0, 260); }} catch (\\Throwable $e) {{ echo get_class($e), $e->getMessage(), $e->getLine(); }} $r = $p = null; D::$z = null; D::$w = []; echo ' | ', md5($visto), substr($visto, 0, 150), "\\n"; if ($v > 2 && $nd == 3 && $fn == {N-1}) {{ $visto = ''; gc_collect_cycles(); $me[] = memory_get_usage(); }} }} echo json_encode($datos), ' memoria de mas: ', $me[2] - $me[1], "\\n";''')
