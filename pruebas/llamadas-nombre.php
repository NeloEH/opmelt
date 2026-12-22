<?php
// llamadas-nombre.php: casos de call_user_func(_array) que la cache de opmelt.llamadas tiene que dejar exactamente igual que PHP (salida, avisos, errores, memoria).
namespace Prueba { function f($a = 1) { return "ns:$a"; } }
namespace {
function uno($a = 0, ...$r) { return "uno:" . json_encode([$a, $r, func_num_args()]); }
function ref(&$x) { $x++; return $x; }
function lanza() { throw new RuntimeException('dentro'); }
function traza() { return array_map(fn($f) => ($f['function'] ?? '') . ':' . ($f['line'] ?? ''), debug_backtrace()); }
/** @deprecated */
#[\Deprecated]
function vieja() { return 'vieja'; }
class A { static function s($x) { return "s:$x"; } function m($x) { return "m:$x"; } private static function p() { return 'p'; } static function llama($c) { return call_user_func($c); } }
set_error_handler(function ($n, $s) { echo "AVISO($n): $s\n"; return true; });
$m0 = memory_get_usage();
$nombres = ['uno', 'UNO', '\\uno', 'Prueba\\f', 'prueba\\F', 'strtoupper', 'no_existe', 'A::s', 'traza', '', 'vieja', 'lanza'];
for ($v = 0; $v < 3; $v++) {
	foreach ($nombres as $n) {
		try { echo $n, ' => ', json_encode(call_user_func($n, 'x')), "\n"; } catch (Throwable $e) { echo $n, ' !! ', get_class($e), ': ', $e->getMessage(), ' @', $e->getLine(), "\n"; }
		try { echo $n, ' => ', json_encode(call_user_func_array($n, ['y', 'z'])), "\n"; } catch (Throwable $e) { echo $n, ' !! ', get_class($e), ': ', $e->getMessage(), "\n"; }
	}
	echo json_encode(call_user_func_array('uno', ['a' => 5])), "\n";            // argumentos con nombre
	$x = 1; echo call_user_func_array('ref', [&$x]), " $x\n";                    // por referencia
	try { echo call_user_func('ref', $x), "\n"; } catch (Throwable $e) { echo get_class($e), "\n"; }
	echo call_user_func([new A, 'm'], 3), call_user_func(['A', 's'], 4), call_user_func(fn() => 'cierre'), "\n";
	try { echo call_user_func('A::p'); } catch (Throwable $e) { echo get_class($e), ': ', $e->getMessage(), "\n"; }
	echo A::llama('A::p'), "\n";
	$d = 'tard' . 'ia'; try { echo call_user_func($d), "\n"; } catch (Throwable $e) { echo get_class($e), ': ', $e->getMessage(), "\n"; }
	if ($v == 1) { function tardia() { return 'tardia'; } }
	echo call_user_func(implode('', array_map('chr', [115, 116, 114, 114, 101, 118])), 'abc'), "\n";   // cadena hecha al ejecutar (no internada)
	set_error_handler(function ($n, $s) { throw new ErrorException($s, 0, $n); });   // el aviso de la funcion obsoleta lanza
	try { echo call_user_func('vieja'), "\n"; } catch (Throwable $e) { echo get_class($e), ': ', $e->getMessage(), "\n"; }
	restore_error_handler();
	try { echo call_user_func($noDefinida ?? 'uno'), "\n"; echo call_user_func($sinDefinir), "\n"; } catch (Throwable $e) { echo get_class($e), ': ', $e->getMessage(), "\n"; }
	echo call_user_func('memory_get_usage') - $m0, "\n";
}
echo memory_get_usage() - $m0, ' ', memory_get_peak_usage() > 0 ? 'pico' : '', "\n";
if (function_exists('opmelt_info')) { $i = opmelt_info(); fwrite(STDERR, json_encode($i['cache_llamadas'] ?? 'sin cache') . "\n"); }
}
