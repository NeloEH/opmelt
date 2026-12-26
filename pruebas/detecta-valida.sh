#!/bin/bash
# detecta-valida.sh: el detector con casos de resultado conocido (PHP suelto en la linea de comandos). Cada caso tiene que dar la misma salida con y sin
# detector y senalar el culpable correcto. Reglas fijadas antes de medir; no dice nada de velocidad.
D=$(mktemp -d); X="-d zend_extension=${EXTSO:-/obra/ext/modules/opmelt.so}"; A=$(dirname "$0"); mal=0
for c in numeros dormir interna consultas basura compila cierre; do
	php $A/detecta-valida.php $c > $D/$c.sin 2>&1; e1=$?; php $X -d opmelt.detecta=$D/$c.tsv $A/detecta-valida.php $c > $D/$c.con 2>&1; e2=$?
	php -n $A/../detector/informe.php $D/$c.tsv --json > $D/$c.json && php -n $A/../detector/informe.php $D/$c.tsv > /dev/null || { echo "MAL $c: falla el informe"; mal=1; }
	[ $e1 = $e2 ] && cmp -s $D/$c.sin $D/$c.con || { echo "MAL $c: la salida cambia"; mal=1; }
done
# (MAS="-d extension=..." anade extensiones: con pcntl y sockets se prueban tambien un proceso hijo y las lecturas con limite de tiempo)
# lo mas facil de romper con una senal, sin OPcache y con el, muestreando cada milisegundo
for o in 0 1; do for v in 1 2 3; do
	Y="-d opcache.enable_cli=$o -d opcache.file_update_protection=0 $MAS"; [ $v = 1 ] && php $Y $A/detecta-dificil.php > $D/dif$o.sin 2>&1
	php $X $Y -d opmelt.detecta=$D/dif$o.tsv -d opmelt.detecta_us=1000 $A/detecta-dificil.php > $D/dif$o.con 2>&1 || { echo "MAL dificil: termina con $?"; mal=1; }
	cmp $D/dif$o.sin $D/dif$o.con && echo "bien dificil    opcache=$o vuelta $v, misma salida" || { echo "MAL dificil: la salida cambia"; diff $D/dif$o.sin $D/dif$o.con | head -5; mal=1; }
done; done
php -r '
$d = $argv[1]; $mal = 0; $j = fn($c) => json_decode(file_get_contents("$d/$c.json"), true); $cpu = fn($r, $k) => 100 * ($r["partes_cpu"][$k] ?? 0) / max(1, $r["muestras"]);
$di = function ($c, $que, $v, $bien) use (&$mal) { printf("%s %-10s %s: %s\n", $bien ? "bien" : "MAL ", $c, $que, is_float($v) ? round($v, 1) : json_encode($v)); $mal |= !$bien; };
$r = $j("numeros"); $di("numeros", "CPU en bucles de numeros >= 90 %", $cpu($r, "b"), $cpu($r, "b") >= 90); $di("numeros", "candidata a nativo", $r["candidatas"][0]["n"] ?? null, ($r["candidatas"][0]["n"] ?? "") === "numeros");
$r = $j("dormir"); $w = ($r["esperas"]["usleep"]["us"] ?? 0) / 1000; $di("dormir", "espera medida, 600-660 ms", $w, $w >= 600 && $w <= 660); $di("dormir", "llamadas a usleep, 30", $r["esperas"]["usleep"]["n"] ?? 0, ($r["esperas"]["usleep"]["n"] ?? 0) === 30);
$r = $j("interna"); $x = 100 * (($r["internas"]["md5"]["n"] ?? 0) + ($r["internas"]["str_repeat"]["n"] ?? 0)) / $r["muestras"]; $di("interna", "md5 y str_repeat >= 90 %", $x, $x >= 90); $di("interna", "sin candidatas", count($r["candidatas"]), !$r["candidatas"]);
$r = $j("consultas"); $h = implode(" | ", array_column($r["hallazgos"], "que")); $di("consultas", "consultas contadas, 40000", $r["esperas"]["PDOStatement::execute"]["n"] ?? 0, ($r["esperas"]["PDOStatement::execute"]["n"] ?? 0) === 40000); $di("consultas", "avisa de la llamada repetida desde Tienda::uno", str_contains($h, "Tienda::uno"), (bool) preg_match("/PDOStatement::execute\(\), 40000 .*Tienda::uno/", $h));
$r = $j("basura"); $di("basura", "recolector >= 10 %", $cpu($r, "g"), $cpu($r, "g") >= 10);
$r = $j("compila"); $di("compila", "compilar >= 50 %", $cpu($r, "c"), $cpu($r, "c") >= 50);
$r = $j("cierre"); $x = array_values(array_filter($r["funciones"], fn($g) => str_contains($g["nombre"], "closure")))[0]["total"] ?? 0; $di("cierre", "el cierre >= 90 %", 100 * $x / $r["muestras"], 100 * $x / $r["muestras"] >= 90);
exit($mal);' $D || mal=1
[ -n "$GUARDA" ] && cp -r $D "$GUARDA"; rm -rf $D; [ $mal = 0 ] && echo "TODO BIEN" || { echo "HAY FALLOS"; exit 1; }
