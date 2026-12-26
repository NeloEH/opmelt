<?php
// detecta-valida.php <caso>: casos de resultado conocido para el detector (pruebas/detecta-valida.sh). Nada de Drupal ni WordPress: PHP suelto.
function numeros(int $n): int { $s = 0; for ($i = 0; $i < $n; $i++) { $s += ($i * 3) % 7; } return $s; }
function dormir(int $n): void { for ($i = 0; $i < $n; $i++) usleep(20000); }
function interna(int $n): string { $h = ''; for ($i = 0; $i < $n; $i++) { $h = md5(str_repeat($h . 'x', 400000)); } return $h; }
class Tienda { function __construct(private PDO $b) {} function uno(int $i): ?array { $q = $this->b->prepare('select * from t where id = ?'); $q->execute([$i]); return $q->fetch(PDO::FETCH_ASSOC) ?: null; } }
function consultas(int $n): int { $b = new PDO('sqlite::memory:'); $b->exec('create table t (id integer primary key, v text)'); $b->beginTransaction(); for ($i = 0; $i < 500; $i++) $b->exec("insert into t values ($i, 'v$i')"); $b->commit(); $t = new Tienda($b); $k = 0; for ($i = 0; $i < $n; $i++) if ($t->uno($i % 500)) $k++; return $k; }
function basura(int $n): int { $l = []; for ($i = 0; $i < $n; $i++) { $a = new stdClass; $b = new stdClass; $a->b = $b; $b->a = $a; $l[$i % 50000] = $a; } return count($l); }
function compila(int $n): int { $k = 0; for ($i = 0; $i < $n; $i++) $k += eval('$x = 0;' . str_repeat('$x = $x + 1; if ($x > 5) { $x = strlen("a" . $x); }', 200) . 'return 1;'); return $k; }
function cierre(int $n): int { return array_sum(array_map(function ($x) { $s = 0; for ($i = 0; $i < 100; $i++) $s = strrev($s . $x); return (int) $s % 7; }, range(1, $n))); }
$c = $argv[1] ?? $_GET['caso'] ?? 'numeros';
echo match ($c) { 'numeros' => numeros(60000000), 'dormir' => dormir(30) ?? 'ok', 'interna' => interna(1200), 'consultas' => consultas(40000), 'basura' => basura(3000000), 'compila' => compila(400), 'cierre' => cierre(60000) }, "\n";
