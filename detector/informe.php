<?php
// informe.php <archivo> [--es|--en] [--ruta=texto] [--top=10] [--todas] [--json] [--candidatas]
// Lee lo que apunta opmelt.detecta y dice en que se va el tiempo, por que, y cuanto se podria ganar como mucho en cada punto.
//   --ruta=texto   solo las peticiones cuya ruta contiene ese texto        --todas  cuenta tambien la primera peticion de cada proceso (arranque en frio)
//   --json         el mismo resultado en JSON                              --candidatas  solo las funciones que merece la pena pasar a codigo nativo
// Los techos no se suman ni son promesas: son lo que se ganaria si ese trabajo desapareciera del todo.
error_reporting(E_ALL); ini_set('memory_limit', '1G');
$op = ['top' => 10, 'ruta' => '', 'es' => (bool) preg_match('/^es/i', (string) (getenv('LC_ALL') ?: getenv('LANG'))), 'todas' => false, 'json' => false, 'candidatas' => false]; $arch = null;
foreach (array_slice($argv, 1) as $a) {
	if ($a === '--es') $op['es'] = true; elseif ($a === '--en') $op['es'] = false;
	elseif (in_array($a, ['--todas', '--json', '--candidatas'], true)) $op[substr($a, 2)] = true;
	elseif (preg_match('/^--(ruta|top)=(.*)$/s', $a, $m)) $op[$m[1]] = $m[1] === 'top' ? max(1, (int) $m[2]) : $m[2];
	elseif ($a[0] !== '-' && $arch === null) $arch = $a; else { fwrite(STDERR, "informe.php: $a?\n"); exit(2); }
}
if ($arch === null) { fwrite(STDERR, "php informe.php <file> [--en|--es] [--ruta=text] [--top=10] [--todas] [--json] [--candidatas]\n"); exit(2); }
$t = fn(string $en, string $es): string => $op['es'] ? $es : $en;
if (!$f = @fopen($arch, 'r')) { fwrite(STDERR, $t("Cannot read $arch\n", "No se puede leer $arch\n")); exit(1); }

// ---- Lectura: I = proceso, F = funcion, R = peticion, S = pila que se repite, P = muestras o esperas de una pila (ext/detecta.c) ----
$F = $S = $info = []; $R = []; $act = []; $frias = []; $malas = $M = $Mc = 0; $base = null; $peso = $distintos = []; // $M: muestras ponderadas; $Mc: contadas
while (($l = fgets($f)) !== false) {
	$c = explode("\t", rtrim($l, "\n"));
	switch ($c[0]) {
		case 'I': if (count($c) < 7) { $malas++; break; } $info = ['formato' => $c[2], 'php' => $c[3], 'sapi' => $c[4], 'us' => max(1, (int) $c[5])]; $base ??= $info['us']; $peso[$c[1]] = $info['us'] / $base; $distintos[$c[5]] = 1;   // cada muestra vale lo que su periodo
			 foreach (explode(';', $c[6]) as $x) { [$k, $v] = explode('=', $x, 2) + [1 => '']; $info['ini'][$k] = $v; } break;
		case 'F': if (count($c) < 7) { $malas++; break; } $F[$c[1]][(int) $c[2]] = ['t' => $c[3], 'n' => $c[4], 'a' => $c[5], 'l' => (int) $c[6]]; break;
		case 'R': unset($act[$c[1]]); if (count($c) < 12) { $malas++; break; }
			if ($op['ruta'] !== '' && !str_contains($c[3], $op['ruta'])) break;
			$r = ['ruta' => $c[3], 'est' => (int) $c[4], 'reloj' => (int) $c[5], 'cpu' => (int) $c[6], 'm' => (int) $c[7], 'perd' => (int) $c[8], 'tarde' => (int) $c[9], 'pico' => (int) $c[10], 'sin' => (int) $c[11], 'w' => $peso[$c[1]] ?? 1, 'p' => []];
			if ($c[2] === '0' && !$op['todas'] && ($info['sapi'] ?? '') !== 'cli') { $frias[] = $r; $act[$c[1]] = [&$frias[count($frias) - 1], $c[2]]; } else { $R[] = $r; $act[$c[1]] = [&$R[count($R) - 1], $c[2]]; } break;
		case 'S': if (count($c) < 4) { $malas++; break; } $S[$c[1]][$c[2]] = array_map(fn($k) => $F[$c[1]][(int) $k] ?? ['t' => '?', 'n' => '?', 'a' => '', 'l' => 0], explode(',', $c[3])); break;
		case 'P': if (count($c) < 9 || !isset($act[$c[1]]) || $act[$c[1]][1] !== $c[2]) break;
			$marcos = []; if ($c[8] !== '' && $c[8][0] === '=') $marcos = $S[$c[1]][substr($c[8], 1)] ?? []; else foreach (explode(',', $c[8]) as $k) $marcos[] = $F[$c[1]][(int) $k] ?? ['t' => '?', 'n' => '?', 'a' => '', 'l' => 0];
			$act[$c[1]][0]['p'][] = [$c[3], $c[4] === '1', (int) $c[5], (int) $c[6], (int) $c[7], $c[8] === '' ? [] : $marcos]; break;
		default: $malas++;
	}
}
unset($act);
// Arranque en frio: tambien la primera vez que se ve una ruta, si en ella se compilo algo (OPcache todavia no tenia esos archivos)
if (!$op['todas'] && ($info['sapi'] ?? '') !== 'cli') { $vista = $q = []; foreach ($R as $r) { $nueva = !isset($vista[$r['ruta']]); $vista[$r['ruta']] = 1; if ($nueva && in_array('c', array_column($r['p'], 0), true)) $frias[] = $r; else $q[] = $r; } $R = $q; unset($q); }
$solo_frias = !$R && $frias; if ($solo_frias) { $R = $frias; $frias = []; }
if (!$R) { fwrite(STDERR, $t("No requests in $arch.\n", "No hay peticiones en $arch.\n")); exit(1); }

// ---- Sumas ----
$tot = ['reloj' => 0, 'cpu' => 0, 'm' => 0, 'perd' => 0, 'sin' => 0]; $rutas = $cat = $fun = $int = $esp = $rep = $comp = []; $carga = 0;
$gr = function (string $n): string { $n = strtolower($n);
	return match (true) { (bool) preg_match('/^(pdo|mysqli|pg_|sqlsrv|oci_|sqlite3|mongodb)/', $n) => 'bd', (bool) preg_match('/^(redis|relay|memcache)/', $n) => 'cache', str_starts_with($n, 'session_') => 'sesion', str_contains($n, 'sleep') => 'pausa',
		(bool) preg_match('/^(curl|soap|socket_|stream_s|fsock|pfsock|dns_|gethost|mail|get_headers|amqp)/', $n) => 'red', (bool) preg_match('/^(sem_|msg_|pcntl_)/', $n) => 'proceso', (bool) preg_match('/^(exec|shell_exec|system|passthru|proc_|popen|pclose)/', $n) => 'proceso', default => 'archivos' }; };
$corto = fn(string $n): string => preg_replace_callback('/\{closure:(.*?)\}/', fn($m) => '{closure:' . basename(str_replace('\\', '/', $m[1])) . '}', $n);
$sitio = fn(array $x): string => $x['t'] === 'i' ? '' : basename($x['a']) . ':' . $x['l'];
$breve = fn(string $n): string => str_contains($p = strstr($n, '::', true) ?: '', '\\') && $p[0] !== '{' ? substr($n, strrpos($p, '\\') + 1) : $n;   // la clase sin su espacio de nombres
$clave = fn(array $x): string => $x['n'] === '{main}' ? '{main} ' . basename($x['a']) : $corto($x['n']);
$mitad = intdiv(count($R), 2); $tarde = ['c' => 0, 'm' => 0];
foreach ($R as $nr => $r) {
	$tot['reloj'] += $r['reloj']; $tot['cpu'] += $r['cpu']; $tot['perd'] += $r['perd']; $tot['sin'] += $r['sin'];
	$q = &$rutas[$r['ruta']]; $q ??= ['n' => 0, 'reloj' => [], 'cpu' => 0, 'espera' => 0, 'consultas' => 0, 'pico' => 0]; $q['n']++; $q['reloj'][] = $r['reloj']; $q['cpu'] += $r['cpu']; $q['pico'] = max($q['pico'], $r['pico']);
	foreach ($r['p'] as [$k, $aut, $lin, $n, $us, $ms]) {
		$u = null; foreach ($ms as $x) if ($x['t'] === 'c' || $x['t'] === 'u') { $u = $x; break; }   // la funcion PHP mas cercana
		if ($k === 'e') { $h = $ms[0]['n'] ?? '?'; $e = &$esp[$h]; $e ??= ['g' => $gr($h), 'n' => 0, 'us' => 0, 'de' => []]; $e['n'] += $n; $e['us'] += $us; $q['espera'] += $us; if ($e['g'] === 'bd' && preg_match('/exec|query/i', $h)) $q['consultas'] += $n;
			// quien la pide de verdad: la cadena de funciones PHP, sin repetir clase (las capas de base de datos suelen ser varias funciones de la misma clase)
			$cad = []; $cl = []; foreach ($ms as $x) { if (!in_array($x['t'], ['c', 'u'], true)) continue; $c1 = strstr($x['n'], '::', true) ?: $x['n']; if (isset($cl[$c1])) continue; $cl[$c1] = 1; $cad[] = $breve($clave($x)); if (count($cad) === 5) break; }
			$cad = implode(' < ', $cad); $d = &$e['de'][$cad]; $d ??= ['n' => 0, 'us' => 0]; $d['n'] += $n; $d['us'] += $us; unset($d, $e);
			if ($n >= 10 && !in_array($gr($h), ['archivos', 'pausa'], true)) { $z = &$rep["$h\t$cad"]; $z ??= ['f' => $h, 'cad' => $cad, 'pet' => 0, 'n' => 0, 'us' => 0, 'max' => 0, 'rutas' => []]; $z['pet']++; $z['n'] += $n; $z['us'] += $us; $z['max'] = max($z['max'], $n); $z['rutas'][$r['ruta']] = 1; unset($z); }
			continue; }
		$Mc += $n; $n *= $r['w']; $M += $n; $cat[$k] = ($cat[$k] ?? 0) + $n; if ($aut) $carga += $n;
		if ($nr >= $mitad) { $tarde['m'] += $n; if ($k === 'c') { $tarde['c'] += $n; $x = $ms && $ms[0]['t'] === 'a' ? $ms[0]['n'] : '?'; $comp[$x] = ($comp[$x] ?? 0) + $n; } }
		if ($k === 'i' && $ms) { $i = &$int[$ms[0]['n'] === '?' ? '__invoke' : $ms[0]['n']];   // sin nombre: funciones temporales de PHP, casi siempre $cierre->__invoke()
			 $i ??= ['n' => 0, 'de' => []]; $i['n'] += $n; if ($u) { $x = $breve($clave($u)); $i['de'][$x] = ($i['de'][$x] ?? 0) + $n; } unset($i); }
		$vis = []; foreach ($ms as $x) { if (!in_array($x['t'], ['c', 'u'], true)) continue; $c1 = $clave($x) . "\t" . $x['a'] . ':' . $x['l']; if (isset($vis[$c1])) continue; $vis[$c1] = 1;
			$g = &$fun[$c1]; $g ??= ['n' => $clave($x), 'nombre' => $x['n'], 'a' => $x['a'], 'l' => $x['l'], 't' => $x['t'], 'propio' => 0, 'interno' => 0, 'total' => 0, 'bucle' => 0, 'lineas' => []]; $g['total'] += $n;
			if (count($vis) === 1) { if ($k === 'i') $g['interno'] += $n; elseif ($k === 'u' || $k === 'b') $g['propio'] += $n; if ($k === 'b') $g['bucle'] += $n; if (in_array($k, ['i', 'u', 'b'], true)) $g['lineas'][$lin] = ($g['lineas'][$lin] ?? 0) + $n; } unset($g); }
	}
	unset($q);
}
$N = count($R); $pc = fn(float $n): float => $M ? 100 * $n / $M : 0.0;                         // % de la CPU
$err = fn(float $n): float => $M ? 196 * sqrt(max($n, 1) / $M * (1 - min($n, $M) / $M) / $Mc) : 0.0;   // margen del 95 % del muestreo, en puntos
$pr = fn(float $us): float => $tot['reloj'] ? 100 * $us / $tot['reloj'] : 0.0;                  // % del tiempo de reloj
$cr = $tot['reloj'] ? $tot['cpu'] / $tot['reloj'] : 0; $de_cpu = fn(float $n): float => $pc($n) * min($cr, 1);   // una parte de la CPU, en % del reloj
$espera = array_sum(array_column($esp, 'us')); $porg = []; foreach ($esp as $e) { $porg[$e['g']] ??= ['n' => 0, 'us' => 0]; $porg[$e['g']]['n'] += $e['n']; $porg[$e['g']]['us'] += $e['us']; }
$ini = $info['ini'] ?? []; $v = fn(string $k): string => strtolower($ini[$k] ?? ''); $si = fn(string $k): bool => in_array($v($k), ['1', 'on', 'yes', 'true'], true); $cli = ($info['sapi'] ?? '') === 'cli';

// ---- Hallazgos: [techo en % del tiempo total, techo en % de la CPU o null, que pasa, que hacer] ----
$H = []; $mas = function (float $n, string $que, string $hacer) use (&$H, $pc, $de_cpu, $err) { $H[] = ['techo_tiempo' => $de_cpu($n), 'techo_cpu' => $pc($n), 'margen_cpu' => $err($n), 'que' => $que, 'hacer' => $hacer]; };
$masr = function (float $us, string $que, string $hacer) use (&$H, $pr) { $H[] = ['techo_tiempo' => $pr($us), 'techo_cpu' => null, 'margen_cpu' => null, 'que' => $que, 'hacer' => $hacer]; };
$nom = fn(array $de, int $k = 3): string => (function () use ($de, $k) { arsort($de); $s = max(1, array_sum($de)); $o = []; foreach (array_slice($de, 0, $k, true) as $n => $x) if (!$o || $x >= 0.01 * $s) $o[] = $n . ' ' . round(100 * $x / $s) . ' %'; return implode(', ', $o); })();
// Compilar: solo cuenta si sigue pasando en la segunda mitad de las peticiones; al principio es normal
if ($tarde['m'] && 100 * $tarde['c'] / $tarde['m'] >= 2) $mas($M * $tarde['c'] / $tarde['m'], $t('PHP keeps compiling files', 'PHP sigue compilando archivos') . ' · ' . $nom(array_combine(array_map(fn($x) => basename((string) $x), array_keys($comp)), $comp)),
	$cli && !$si('opcache.enable_cli') ? $t('Normal in the command line, where OPcache is off. It only matters for commands that run very often.', 'Es normal en la línea de comandos, donde OPcache está apagado. Solo importa en órdenes que se lanzan muchísimas veces.')
	: (!$si('opcache.enable') ? $t('OPcache is off: turn it on (opcache.enable=1).', 'OPcache está apagado: enciéndelo (opcache.enable=1).') : $t('OPcache is on but some code is not kept: look for eval() and generated files, and check that opcache.memory_consumption and opcache.max_accelerated_files are large enough.', 'OPcache está encendido pero parte del código no se guarda: busca eval() y archivos generados, y mira si opcache.memory_consumption y opcache.max_accelerated_files se quedan cortos.')));
foreach ($fun as $g) if ($g['nombre'] === 'Composer\Autoload\ClassLoader::findFileWithExtension' && $pc($g['total']) >= 1) $mas($g['total'], $t('Composer looks for classes on disk, folder by folder', 'Composer busca las clases en el disco, carpeta por carpeta'), $t('Run «composer dump-autoload --optimize» on every deploy: classes come from a list and the disk is not touched. If you already do, these are classes the application adds while starting (modules, plug-ins) and are not in the list: with APCu, Composer\'s autoloader can remember where each one is.', 'Ejecuta «composer dump-autoload --optimize» en cada despliegue: las clases salen de una lista y no se toca el disco. Si ya lo haces, estas son clases que la aplicación añade al arrancar (módulos, plugins) y no están en la lista: con APCu, el autoloader de Composer puede recordar dónde está cada una.'));
if (($g1 = $cat['g'] ?? 0) && $pc($g1) >= 2) $mas($g1, $t('The garbage collector runs a lot', 'El recolector de memoria trabaja mucho'), $t('Many objects point to each other. Look for large structures kept alive for the whole request.', 'Hay muchos objetos que se apuntan entre sí. Busca estructuras grandes que se conservan toda la petición.'));
if (($n1 = $cat['n'] ?? 0) && $pc($n1) >= 5) $mas($n1, $t('Opening PHP files (include/require)', 'Abrir archivos PHP (include/require)'), $si('opcache.validate_timestamps') ? $t('On a site that only changes on deploy, opcache.validate_timestamps=0 stops PHP from checking the disk (then reload PHP-FPM on every deploy).', 'En un sitio que solo cambia al desplegar, opcache.validate_timestamps=0 evita que PHP mire el disco (y entonces hay que recargar PHP-FPM en cada despliegue).') : $t('Fewer or larger files, or opcache.preload for the ones used on every page.', 'Menos archivos, u opcache.preload para los que se usan en todas las páginas.'));
$bd = $t('Every query also costs CPU: fewer queries, or fewer rows, is the way to lower it.', 'Cada consulta también cuesta CPU: se baja con menos consultas o menos filas.');
$pista = ['/^(pdo|mysqli|pg_|sqlite)/' => $bd,'/^unserialize$/' => $t('Data is being rebuilt from text. Cache less data per entry, or store it as a PHP file that OPcache keeps ready.', 'Se están reconstruyendo datos a partir de texto. Guarda menos datos por entrada de caché, o guárdalos como archivo PHP, que OPcache tiene ya listo.'),
	'/^(file_exists|is_file|is_dir|is_readable|stat|filemtime|filesize|scandir|glob|realpath|opendir|readdir)$/' => $t('The disk is asked the same things on every request. Remember the answer (a class map, a cached list).', 'En cada petición se pregunta lo mismo al disco. Recuerda la respuesta (mapa de clases, lista en caché).'),
	'/^preg_/' => $si('pcre.jit') ? $t('Look at the expression and at how many times it runs; a plain str_* function is usually cheaper.', 'Mira la expresión y cuántas veces se ejecuta; una función str_* normal suele costar menos.') : $t('pcre.jit is off: turn it on. Then look at how many times the expression runs.', 'pcre.jit está apagado: enciéndelo. Después mira cuántas veces se ejecuta la expresión.'),
	'/^(password_hash|password_verify|crypt|hash_pbkdf2)$/' => $t('Slow on purpose, for security. Do not weaken it; just check it only runs at login.', 'Es lento a propósito, por seguridad. No lo debilites; comprueba solo que se use únicamente al iniciar sesión.'),
	'/^(array_|in_array|u?[akr]*sort$)/' => $t('Check the size of the array and whether it is walked again and again: a lookup by key avoids the walk.', 'Mira el tamaño del array y si se recorre una y otra vez: buscar por clave evita el recorrido.')];
foreach ($int as $n => $i) if ($pc($i['n']) >= 5) { $h = $t('See who calls it and how often; the result can sometimes be kept.', 'Mira quién la llama y cuántas veces; a veces el resultado se puede guardar.'); foreach ($pista as $re => $x) if (preg_match($re, strtolower($n))) $h = $x; $mas($i['n'], $t("PHP's own function $n()", "Función propia de PHP $n()") . ' · ' . $t('called from ', 'la llama ') . $nom($i['de']), $h); }
$cand = []; foreach ($fun as $g) {
	if ($g['bucle'] >= 0.6 * ($g['propio'] + $g['interno']) && $pc($g['bucle']) >= 5) $cand[] = $g + ['cpu' => $pc($g['bucle']), 'tiempo' => $de_cpu($g['bucle'])];
	elseif ($pc($g['propio']) >= 5) { arsort($g['lineas']); $mas($g['propio'], $t('PHP function ', 'Función PHP ') . $g['n'] . ' (' . basename($g['a']) . ':' . array_key_first($g['lineas']) . ')', $t('Its own code, not what it calls. Look at that line first: usually it runs too many times.', 'Es su propio código, no lo que llama. Mira primero esa línea: casi siempre se ejecuta demasiadas veces.')); }
}
usort($cand, fn($a, $b) => $b['cpu'] <=> $a['cpu']);
uasort($rep, fn($a, $b) => $b['us'] <=> $a['us']); foreach (array_slice($rep, 0, 5) as $z) if ($pr($z['us']) >= 1 || $z['n'] / $z['pet'] >= 30) $masr($z['us'] * (1 - $z['pet'] / $z['n']), sprintf($t('The same call to %s, %d times per request, from %s', 'La misma llamada a %s, %d veces por petición, desde %s'), $z['f'] . '()', round($z['n'] / $z['pet']), $z['cad'] ?: '?'), $t('Ask for everything at once instead of one by one inside a loop.', 'Pide todo de una vez en lugar de uno a uno dentro de un bucle.'));
$ge = ['bd' => [$t('Waiting for the database', 'Esperar a la base de datos'), $t('See below who asks. If it reads: slow queries (slow log, EXPLAIN) and missing indexes. If it writes many small things: the disk (innodb_flush_log_at_trx_commit) or grouping them in one transaction.', 'Abajo se ve quién las pide. Si son lecturas: consultas lentas (slow log, EXPLAIN) e índices que falten. Si son muchas escrituras pequeñas: el disco (innodb_flush_log_at_trx_commit) o juntarlas en una transacción.'), 10], 'cache' => [$t('Waiting for the cache server', 'Esperar al servidor de caché'), $t('Ask for several keys in one call.', 'Pide varias claves en una sola llamada.'), 5],
	'red' => [$t('Waiting for other servers', 'Esperar a otros servidores'), $t('Keep the answer in a cache, set a short time limit, or do it outside the request (a queue or cron).', 'Guarda la respuesta en caché, pon un límite de tiempo corto, o hazlo fuera de la petición (cola o cron).'), 3], 'sesion' => [$t('Waiting for the session', 'Esperar a la sesión'), $t('Two requests of the same user wait for each other. Call session_write_close() as soon as the session is no longer written.', 'Dos peticiones del mismo usuario se esperan entre sí. Llama a session_write_close() en cuanto ya no se escriba en la sesión.'), 2],
	'pausa' => [$t('Pauses written in the code (sleep)', 'Pausas escritas en el código (sleep)'), $t('Remove them from web requests.', 'Quítalas de las peticiones web.'), 0.5], 'proceso' => [$t('Waiting for other programs', 'Esperar a otros programas'), $t('Run them outside the request (a queue or cron).', 'Lánzalos fuera de la petición (cola o cron).'), 2], 'archivos' => [$t('Waiting for files or URLs', 'Esperar a archivos o direcciones web'), $t('Check whether it is a slow disk, a network folder or an address opened with file_get_contents().', 'Mira si es un disco lento, una carpeta de red o una dirección web abierta con file_get_contents().'), 3]];
foreach ($porg as $g => $e) if ($pr($e['us']) >= $ge[$g][2]) { $de = []; foreach ($esp as $h => $x) if ($x['g'] === $g) $de["$h()"] = $x['us']; $masr($e['us'], $ge[$g][0] . ' · ' . $nom($de), $ge[$g][1]); }
usort($H, fn($a, $b) => $b['techo_tiempo'] <=> $a['techo_tiempo']);
$aj = []; if ($si('xdebug')) $aj[] = $t('Xdebug is loaded: it slows everything down. Never on a live site.', 'Xdebug está cargado: lo frena todo. Nunca en un sitio en marcha.'); elseif ($si('observer')) $aj[] = $t('Another extension watches every function call (a monitoring agent?): it has a cost.', 'Otra extensión vigila cada llamada a función (¿un agente de monitorización?): eso tiene un coste.');
if (!$cli && isset($ini['opcache.enable']) && !$si('opcache.enable')) $aj[] = $t('OPcache is off.', 'OPcache está apagado.'); if (isset($ini['pcre.jit']) && !$si('pcre.jit')) $aj[] = $t('pcre.jit is off.', 'pcre.jit está apagado.');
if ($v('zend.assertions') === '1') $aj[] = $t('zend.assertions=1 is a development setting; use -1 on a live site.', 'zend.assertions=1 es un ajuste de desarrollo; en un sitio en marcha, -1.');

// ---- Salida ----
if ($op['candidatas']) { foreach ($cand as $g) printf("%s\t%s:%d\t%.1f\n", $g['nombre'], $g['a'], $g['l'], $g['cpu']); exit; }
uasort($rutas, fn($a, $b) => array_sum($b['reloj']) <=> array_sum($a['reloj'])); uasort($esp, fn($a, $b) => $b['us'] <=> $a['us']); $prop = $fun; uasort($prop, fn($a, $b) => $b['propio'] + $b['interno'] <=> $a['propio'] + $a['interno']); uasort($int, fn($a, $b) => $b['n'] <=> $a['n']);
$resto = max(0, $tot['reloj'] - $tot['cpu'] - $espera);
if ($op['json']) { $l = fn(array $a) => array_slice($a, 0, $op['top'], true); echo json_encode(['peticiones' => $N, 'muestras' => $Mc, 'sin_nombre' => $tot['sin'], 'perdidas' => $tot['perd'], 'info' => $info, 'reloj_us' => $tot['reloj'], 'cpu_us' => $tot['cpu'], 'esperas_us' => $espera, 'partes_cpu' => $cat, 'cargando_clases' => $carga,
	'rutas' => array_map(fn($q) => ['reloj' => array_sum($q['reloj']) / $q['n']] + $q, $l($rutas)), 'hallazgos' => $H, 'candidatas' => $cand, 'funciones' => $l(array_values($prop)), 'internas' => $l($int), 'esperas' => $l($esp), 'ajustes' => $aj], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PRETTY_PRINT), "\n"; exit; }
$largo = fn(string $s): int => preg_match_all('/./us', $s) ?: strlen($s);   // sin mbstring: puede no estar
$ms = fn(float $us): string => number_format($us / 1000, $us < 9950 ? 1 : 0, '.', ''); $lin = fn(string $s) => print("\n" . $s . "\n" . str_repeat('-', $largo($s)) . "\n"); $ancho = fn(string $s, int $n): string => $largo($s) > $n ? (preg_match('/^.{' . ($n - 1) . '}/us', $s, $m) ? $m[0] : substr($s, 0, $n - 1)) . '…' : $s . str_repeat(' ', $n - $largo($s));
printf($t("Opmelt detector · PHP %s (%s) · %d requests · %d CPU samples\n", "Detector de Opmelt · PHP %s (%s) · %d peticiones · %d muestras de CPU\n"), $info['php'] ?? '?', $info['sapi'] ?? '?', $N, $Mc);
if ($frias) printf($t("Not counted: %d requests made while PHP was still warming up. --todas counts them.\n", "Sin contar %d peticiones hechas mientras PHP se calentaba. Con --todas se cuentan.\n"), count($frias));
if ($solo_frias) echo $t("Only first requests of each process: they start cold, so do not trust these figures for normal use.\n", "Solo hay primeras peticiones de cada proceso: arrancan en frío, así que estas cifras no valen para el uso normal.\n");
if ($Mc < 1000) printf($t("Few samples: small percentages are not reliable yet (about %d requests more would do).\n", "Pocas muestras: los porcentajes pequeños todavía no son fiables (harían falta unas %d peticiones más).\n"), ceil((1000 - $Mc) / max($Mc / $N, 0.1)));
if ($tot['perd'] > 0.02 * max(1, $Mc)) printf($t("Samples lost: %d.\n", "Muestras perdidas: %d.\n"), $tot['perd']);
if (count($distintos) > 1) echo $t("The file mixes several sampling periods (opmelt.detecta_us); each sample counts for its own.\n", "El archivo mezcla varios periodos de muestreo (opmelt.detecta_us); cada muestra cuenta según el suyo.\n");
if ($tot['sin'] > 0) printf($t("Functions without a name because the tables were full: %d. Some are missing below.\n", "Funciones sin nombre porque las tablas se llenaron: %d. Abajo faltan algunas.\n"), $tot['sin']);
if ($malas) printf($t("Lines not understood: %d.\n", "Líneas que no se entienden: %d.\n"), $malas);
printf($t("Average request: %s ms = %s ms of CPU + %s ms waiting.\n", "Petición media: %s ms = %s ms de CPU + %s ms de espera.\n"), $ms($tot['reloj'] / $N), $ms($tot['cpu'] / $N), $ms(max(0, $tot['reloj'] - $tot['cpu']) / $N));

$lin($t('What to look at first', 'Qué mirar primero')); $k = 0;
foreach (array_slice($H, 0, $op['top']) as $h) { printf("%2d. %s\n    %s\n    %s\n", ++$k, $h['que'], sprintf($t('Ceiling: %.1f %% of the time', 'Techo: %.1f %% del tiempo'), $h['techo_tiempo']) . ($h['techo_cpu'] !== null ? sprintf($t(' (%.1f ± %.1f %% of the CPU)', ' (%.1f ± %.1f %% de la CPU)'), $h['techo_cpu'], $h['margen_cpu']) : ''), $h['hacer']); }
if (!$H) echo $t("Nothing stands out: the time is spread over many small things.\n", "Nada destaca: el tiempo está repartido en muchas cosas pequeñas.\n");
else echo $t("The ceiling is what you would save if that work disappeared completely. Ceilings overlap: do not add them up.\n", "El techo es lo que se ganaría si ese trabajo desapareciera del todo. Unos incluyen a otros: no se suman.\n");
foreach ($aj as $a) echo " ! $a\n";

$lin($t('Loops that could become native code', 'Bucles que podrían pasar a código nativo'));
foreach (array_slice($cand, 0, $op['top']) as $g) { arsort($g['lineas']); printf("  %s (%s, %s %d) · %s\n", $g['n'], $sitio($g), $t('line', 'línea'), array_key_first($g['lineas']), sprintf($t('%.1f %% of the CPU', '%.1f %% de la CPU'), $g['cpu'])); }
if ($cand) echo $t("Candidates, not a promise: in the loops tried, native code took 20 to 60 % less time. Convert them and measure (pruebas/detecta-nativo.sh).\n", "Son candidatas, no una promesa: en los bucles probados, el código nativo tardó entre un 20 y un 60 % menos. Hay que convertirlas y medir (pruebas/detecta-nativo.sh).\n");
else echo $t("None: no loop of numbers uses 5 % of the CPU here, so native code would hardly be noticed.\n", "Ninguno: aquí ningún bucle de números llega al 5 % de la CPU, así que el código nativo apenas se notaría.\n");

$lin($t('Where the time goes', 'En qué se va el tiempo'));
$partes = []; foreach (['u' => $t('PHP code of the application', 'Código PHP de la aplicación'), 'b' => $t('Loops of numbers and comparisons', 'Bucles de números y comparaciones'), 'i' => $t('PHP\'s own functions', 'Funciones propias de PHP'), 'n' => $t('Opening PHP files', 'Abrir archivos PHP'), 'd' => $t('Declaring classes', 'Declarar clases'), 'c' => $t('Compiling PHP', 'Compilar PHP'), 'g' => $t('Garbage collector', 'Recolector de memoria'), 'x' => $t('Outside PHP code (start and end)', 'Fuera del código PHP (inicio y fin)')] as $c1 => $n) if (!empty($cat[$c1])) $partes[$n] = $de_cpu($cat[$c1]);
foreach ($porg as $g => $e) $partes[$ge[$g][0]] = $pr($e['us']); if ($pr($resto) >= 0.5) $partes[$t('Waiting, no known reason (busy server, other calls)', 'Espera sin causa conocida (servidor ocupado, otras llamadas)')] = $pr($resto);
arsort($partes); foreach ($partes as $n => $x) if ($x >= 0.1) printf("  %5.1f %%  %s\n", $x, $n);
if ($pc($carga) >= 1) printf($t("  (loading classes, already included above: %.1f %% of the CPU)\n", "  (cargar clases, ya incluido arriba: %.1f %% de la CPU)\n"), $pc($carga));

$lin($t('Requests that use the most time', 'Peticiones que más tiempo gastan')); printf("  %s %7s %9s %9s %9s %8s %8s\n", $ancho($t('Address', 'Dirección'), 52), $t('Times', 'Veces'), $t('Mean ms', 'Media ms'), 'p95 ms', 'CPU ms', $t('Queries', 'Consult.'), $t('Load', 'Carga'));
foreach (array_slice($rutas, 0, $op['top'], true) as $n => $q) { sort($q['reloj']); printf("  %s %7d %9s %9s %9s %8.1f %6.1f %%\n", $ancho((string) $n, 52), $q['n'], $ms(array_sum($q['reloj']) / $q['n']), $ms($q['reloj'][(int) ceil(0.95 * $q['n']) - 1]), $ms($q['cpu'] / $q['n']), $q['consultas'] / $q['n'], $pr(array_sum($q['reloj']))); }

$lin($t('PHP functions that use the most CPU', 'Funciones PHP que más CPU gastan')); printf("  %8s %8s %8s  %s\n", $t('Own', 'Propia'), $t('Internal', 'Interna'), $t('With all', 'Con todo'), $t('Function', 'Función'));
foreach (array_slice($prop, 0, $op['top']) as $g) { arsort($g['lineas']); printf("  %6.1f %% %6.1f %% %6.1f %%  %s (%s)\n", $pc($g['propio']), $pc($g['interno']), $pc($g['total']), $g['n'], basename($g['a']) . ':' . array_key_first($g['lineas'])); }
$lin($t('PHP\'s own functions that use the most CPU', 'Funciones propias de PHP que más CPU gastan')); foreach (array_slice($int, 0, $op['top'], true) as $n => $i) printf("  %6.1f %%  %s() · %s\n", $pc($i['n']), $n, $nom($i['de'], 2));
if ($esp) { $lin($t('What it waits for', 'A qué se espera')); foreach (array_slice($esp, 0, $op['top'], true) as $n => $e) { if ($pr($e['us']) < 0.1) continue; uasort($e['de'], fn($a, $b) => $b['us'] <=> $a['us']); printf("  %5.1f %%  %s() · %s\n", $pr($e['us']), $n, sprintf($t('%.1f calls and %s ms per request', '%.1f llamadas y %s ms por petición'), $e['n'] / $N, $ms($e['us'] / $N))); foreach (array_slice($e['de'], 0, 2, true) as $c1 => $d) printf("           %s ms · %s\n", $ms($d['us'] / $N), $c1 ?: '?'); } }
