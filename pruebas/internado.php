<?php
// Igualdad de unserialize() con la cache de claves internadas: claves que chocan en la cache (mismo largo, mismos 8 primeros y 8 ultimos bytes), con
// bytes nulos, vacias, numericas, largas, de objetos y propiedades privadas, repetidas en el mismo dato y entre datos. Imprime un resumen de todo.
class P { public $uno = 1; protected $dos = 2; private $tres = 3; public $abcdefgh_X_ijklmnop; }
$claves = ['', 'a', 'id', 'title', '0', '12', '-3', '007', "nul\0nul", 'abcdefgh_1_ijklmnop', 'abcdefgh_2_ijklmnop', 'abcdefgh_X_ijklmnop', str_repeat('k', 200), str_repeat('k', 199) . 'j', 'uno', 'dos', 'tres', "\0*\0dos", "\0P\0tres"];
$sal = [];
for ($i = 0; $i < 300; $i++) {
    $a = []; foreach ($claves as $j => $k) $a[$k] = $i * 100 + $j;
    $a['n' . $i] = [$claves[$i % count($claves)] => $i, 'abcdefgh_' . ($i % 3) . '_ijklmnop' => 'v'];
    $o = new P; $o->abcdefgh_X_ijklmnop = $i; $a['obj'] = $o;
    $u = unserialize(serialize($a));
    $sal[] = md5(serialize($u)) . ' ' . md5(var_export(array_keys($u), true)) . ' ' . count($u) . ' ' . md5(json_encode(array_map(fn($k) => [$k, gettype($k)], array_keys($u['n' . $i]))));
    if ($i % 50 == 0) { $s = serialize(['abcdefgh_1_ijklmnop' => 1, 'abcdefgh_2_ijklmnop' => 2]); for ($z = 0; $z < 3; $z++) $sal[] = json_encode(unserialize($s)); }
}
// la misma clave como cadena nueva (no internada) y luego internada por el codigo
$x = unserialize('a:1:{s:9:"nuevaXYZ1";i:1;}'); $sal[] = json_encode($x); $y = ['nuevaXYZ1' => 2]; $sal[] = json_encode(unserialize('a:1:{s:9:"nuevaXYZ1";i:1;}') + $y);
echo md5(implode("\n", $sal)), ' ', count($sal), "\n";
