<?php
// fcgi.php <socket> <script> [segundos]: pide <script> al pool de PHP-FPM por FastCGI, directo al socket, e imprime el cuerpo de la respuesta.
// Lo usa ubuntu.sh para comprobar el servicio sin pasar por el servidor web. El plazo es para toda la peticion. Sale con 1 si no hay una respuesta
// completa: cabeceras de ocho bytes leidas enteras, version 1, la misma peticion, y el final (END_REQUEST con «peticion completa»).
[$_, $sock, $script] = $argv; $fin_plazo = microtime(true) + (float) ($argv[3] ?? 5);
function falla(string $m): never { fwrite(STDERR, "fcgi: $m\n"); exit(1); }
function queda(): float { global $fin_plazo; $q = $fin_plazo - microtime(true); if ($q <= 0) falla('se acabo el plazo'); return $q; }
$dir = str_starts_with($sock, '/') ? "unix://$sock" : "tcp://$sock";
$s = @stream_socket_client($dir, $en, $es, queda());
if (!$s) falla("no conecta con $sock: $es");
// lee exactamente $n bytes antes del plazo
function lee($s, int $n): string {
	$b = '';
	while (strlen($b) < $n) {
		$q = queda(); stream_set_timeout($s, (int) $q, (int) (fmod($q, 1) * 1e6));
		$c = fread($s, $n - strlen($b));
		if ($c === false || $c === '') { if (stream_get_meta_data($s)['timed_out']) falla('se acabo el plazo'); if (feof($s)) falla('conexion cerrada a mitad de respuesta'); continue; }
		$b .= $c;
	}
	return $b;
}
function registro(int $tipo, string $datos): string { return pack('CCnnCx', 1, $tipo, 1, strlen($datos), 0) . $datos; }
function par(string $k, string $v): string {
	$l = fn($n) => $n < 128 ? chr($n) : pack('N', $n | 0x80000000);
	return $l(strlen($k)) . $l(strlen($v)) . $k . $v;
}
$p = ['SCRIPT_FILENAME' => $script, 'SCRIPT_NAME' => '/' . basename($script), 'REQUEST_METHOD' => 'GET', 'QUERY_STRING' => '',
      'SERVER_PROTOCOL' => 'HTTP/1.1', 'GATEWAY_INTERFACE' => 'CGI/1.1', 'REMOTE_ADDR' => '127.0.0.1', 'SERVER_NAME' => 'localhost', 'SERVER_PORT' => '80'];
$d = ''; foreach ($p as $k => $v) $d .= par($k, $v);
$m = registro(1, pack('nCx5', 1, 0)) . registro(4, $d) . registro(4, '') . registro(5, '');
for ($e = 0; $e < strlen($m); ) { queda(); $w = fwrite($s, substr($m, $e)); if (!$w) falla('no se pudo enviar la peticion'); $e += $w; }
$salida = '';
while (true) {
	$h = unpack('Cv/Ctipo/nid/nlargo/Crelleno', lee($s, 8));
	if ($h['v'] !== 1 || $h['id'] !== 1) falla('respuesta que no es de esta peticion');
	$cuerpo = substr(lee($s, $h['largo'] + $h['relleno']), 0, $h['largo']);
	if ($h['tipo'] === 6) $salida .= $cuerpo;
	elseif ($h['tipo'] === 3) { if (strlen($cuerpo) !== 8 || ord($cuerpo[4]) !== 0) falla('la peticion no termino bien'); break; }
	elseif ($h['tipo'] !== 7) falla("registro inesperado ({$h['tipo']})");
}
fclose($s);
$i = strpos($salida, "\r\n\r\n"); if ($i === false) falla('respuesta sin cabeceras');
if (preg_match('/^Status:\s*(\d+)/mi', substr($salida, 0, $i), $c) && $c[1] !== '200') falla("el pool respondio {$c[1]}");
echo substr($salida, $i + 4);
