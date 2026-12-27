<?php
/* examen2.php [caso] [vueltas]: segundo grupo de programas apartados. */

/* ---------- Generador de datos con semilla ---------- */
class Semilla
{
    private int $estado;

    public function __construct(int $inicio)
    {
        $this->estado = $inicio;
    }

    public function entre(int $min, int $max): int
    {
        $this->estado = ($this->estado * 1103515245 + 12345) & 0x7fffffff;
        return $min + ($this->estado >> 8) % ($max - $min + 1);
    }

    public function uno(array $opciones)
    {
        return $opciones[$this->entre(0, count($opciones) - 1)];
    }
}

/* ---------- 1. Importar clientes desde filas de texto ---------- */
class ErrorDeFila extends Exception
{
    public function __construct(string $mensaje, public readonly string $campo)
    {
        parent::__construct($mensaje);
    }
}

class ImportadorClientes
{
    public array $errores = [];
    public array $clientes = [];
    private array $correos = [];

    public function importar(array $lineas): void
    {
        $cabecera = array_map('trim', explode(';', array_shift($lineas)));
        foreach ($lineas as $num => $linea) {
            if (trim($linea) === '') {
                continue;
            }
            $valores = explode(';', $linea);
            try {
                if (count($valores) !== count($cabecera)) {
                    throw new ErrorDeFila('número de columnas incorrecto', 'fila');
                }
                $fila = $this->transformar(array_combine($cabecera, $valores));
                $this->clientes[] = $fila;
            } catch (ErrorDeFila $e) {
                $this->errores[$e->campo][] = ($num + 2) . ': ' . $e->getMessage();
            }
        }
    }

    private function transformar(array $fila): array
    {
        $nombre = ucwords(strtolower(trim($fila['nombre'])));
        if (strlen($nombre) < 3) {
            throw new ErrorDeFila('nombre demasiado corto', 'nombre');
        }
        $correo = strtolower(trim($fila['correo']));
        if (!$this->correoValido($correo)) {
            throw new ErrorDeFila("correo no válido: $correo", 'correo');
        }
        if (isset($this->correos[$correo])) {
            throw new ErrorDeFila("correo repetido: $correo", 'correo');
        }
        $this->correos[$correo] = true;

        $edad = trim($fila['edad']);
        if ($edad === '') {
            $edad = null;
        } elseif (!ctype_digit($edad) || (int) $edad < 18 || (int) $edad > 110) {
            throw new ErrorDeFila("edad fuera de rango: $edad", 'edad');
        } else {
            $edad = (int) $edad;
        }

        $telefono = '';
        $bruto = $fila['telefono'];
        for ($i = 0; $i < strlen($bruto); $i++) {
            if ($bruto[$i] >= '0' && $bruto[$i] <= '9') {
                $telefono .= $bruto[$i];
            }
        }
        if (strlen($telefono) === 9) {
            $telefono = '51' . $telefono;
        }

        return [
            'nombre' => $nombre,
            'correo' => $correo,
            'edad' => $edad,
            'telefono' => $telefono === '' ? null : '+' . $telefono,
            'saldo' => (int) round((float) str_replace(',', '.', $fila['saldo']) * 100),
            'activo' => in_array(strtolower(trim($fila['activo'])), ['si', 's', '1', 'true'], true),
        ];
    }

    private function correoValido(string $correo): bool
    {
        $partes = explode('@', $correo);
        if (count($partes) !== 2 || $partes[0] === '' || strpos($partes[1], '.') === false) {
            return false;
        }
        return strspn($partes[0], 'abcdefghijklmnopqrstuvwxyz0123456789._-') === strlen($partes[0]);
    }
}

function filas_de_clientes(int $n): array
{
    $s = new Semilla(77);
    $lineas = ['nombre; correo; edad; telefono; saldo; activo'];
    for ($i = 0; $i < $n; $i++) {
        $nombre = $s->uno(['ANA', 'luis', 'Marta', 'jOSE', 'Eva', 'x', 'Rosa']) . ' ' . $s->uno(['PEREZ', 'quispe', 'Rojas', 'diaz', '']);
        $correo = $s->uno(['ana', 'Luis.P', 'marta_r', 'jose', 'mal correo']) . $s->entre(1, $n) . $s->uno(['@correo.com', '@Empresa.pe', '@sitio.org', '@roto']);
        $edad = $s->uno(['', '25', ' 41', '63 ', '17', 'abc', '38', '52']);
        $telefono = $s->uno(['', '984-123-' . $s->entre(100, 999), '(51) 984 555 ' . $s->entre(100, 999)]);
        $lineas[] = "$nombre; $correo;$edad;$telefono;" . $s->entre(0, 9000) . ',' . $s->entre(10, 99) . ';' . $s->uno(['si', 'no', 'S', '0', '1']) . ($s->entre(0, 30) === 0 ? ';sobra' : '');
    }
    return $lineas;
}

/* ---------- 2. Conversor de notas con marcas a HTML ---------- */
class ConversorNotas
{
    private $html = [];
    private $parrafo = [];
    private $lista = null;
    private $enCodigo = false;
    private $indice = [];

    public function convertir(string $texto): string
    {
        $this->html = [];
        $this->parrafo = [];
        $this->lista = null;
        $this->enCodigo = false;
        $this->indice = [];
        foreach (explode("\n", $texto) as $linea) {
            $this->linea(rtrim($linea));
        }
        $this->cerrarBloques();
        $indice = '';
        foreach ($this->indice as [$nivel, $id, $titulo]) {
            $indice .= str_repeat('  ', $nivel - 1) . "<a href=\"#$id\">$titulo</a>\n";
        }
        return $indice . implode("\n", $this->html);
    }

    private function linea(string $linea): void
    {
        if (str_starts_with($linea, '```')) {
            $this->cerrarBloques();
            $this->html[] = $this->enCodigo ? '</code></pre>' : '<pre><code>';
            $this->enCodigo = !$this->enCodigo;
            return;
        }
        if ($this->enCodigo) {
            $this->html[] = htmlspecialchars($linea);
            return;
        }
        if ($linea === '') {
            $this->cerrarBloques();
            return;
        }
        if ($linea[0] === '#') {
            $this->cerrarBloques();
            $nivel = strspn($linea, '#');
            $titulo = $this->enLinea(trim(substr($linea, $nivel)));
            $id = $this->identificador($titulo) . '-' . count($this->indice);
            $this->indice[] = [$nivel, $id, $titulo];
            $this->html[] = "<h$nivel id=\"$id\">$titulo</h$nivel>";
            return;
        }
        if (str_starts_with($linea, '- ')) {
            $this->elemento('ul', substr($linea, 2));
            return;
        }
        if (preg_match('/^\d+\. (.*)$/', $linea, $m)) {
            $this->elemento('ol', $m[1]);
            return;
        }
        if ($this->lista !== null) {
            $this->cerrarBloques();
        }
        $this->parrafo[] = $this->enLinea($linea);
    }

    private function elemento(string $tipo, string $texto): void
    {
        if ($this->lista !== $tipo) {
            $this->cerrarBloques();
            $this->html[] = "<$tipo>";
            $this->lista = $tipo;
        }
        $this->html[] = '  <li>' . $this->enLinea($texto) . '</li>';
    }

    private function cerrarBloques(): void
    {
        if ($this->parrafo) {
            $this->html[] = '<p>' . implode(' ', $this->parrafo) . '</p>';
            $this->parrafo = [];
        }
        if ($this->lista !== null) {
            $this->html[] = "</{$this->lista}>";
            $this->lista = null;
        }
    }

    private function enLinea(string $t): string
    {
        $salida = '';
        $negrita = false;
        $cursiva = false;
        $n = strlen($t);
        for ($i = 0; $i < $n; $i++) {
            $c = $t[$i];
            switch ($c) {
                case '*':
                    if ($i + 1 < $n && $t[$i + 1] === '*') {
                        $salida .= $negrita ? '</strong>' : '<strong>';
                        $negrita = !$negrita;
                        $i++;
                    } else {
                        $salida .= $cursiva ? '</em>' : '<em>';
                        $cursiva = !$cursiva;
                    }
                    break;
                case '`':
                    $fin = strpos($t, '`', $i + 1);
                    if ($fin === false) {
                        $salida .= $c;
                    } else {
                        $salida .= '<code>' . htmlspecialchars(substr($t, $i + 1, $fin - $i - 1)) . '</code>';
                        $i = $fin;
                    }
                    break;
                case '[':
                    $medio = strpos($t, '](', $i);
                    $fin = $medio === false ? false : strpos($t, ')', $medio);
                    if ($fin === false) {
                        $salida .= $c;
                    } else {
                        $salida .= '<a href="' . htmlspecialchars(substr($t, $medio + 2, $fin - $medio - 2)) . '">' . substr($t, $i + 1, $medio - $i - 1) . '</a>';
                        $i = $fin;
                    }
                    break;
                case '<':
                    $salida .= '&lt;';
                    break;
                case '&':
                    $salida .= '&amp;';
                    break;
                default:
                    $salida .= $c;
            }
        }
        return $salida;
    }

    private function identificador(string $titulo): string
    {
        $limpio = preg_replace('/[^a-z0-9]+/', '-', strtolower(strip_tags($titulo)));
        return trim($limpio, '-');
    }
}

function nota_de_ejemplo(int $secciones): string
{
    $t = '';
    for ($i = 1; $i <= $secciones; $i++) {
        $t .= "# Capítulo $i: el *viaje*\n\nHoy salimos **temprano** hacia el valle & el camino estaba seco.\nLuego paramos en [la posada $i](https://ejemplo.test/posada?id=$i&x=1) a comer.\n\n";
        $t .= "## Lista $i\n\n- agua y `pan < vino`\n- una **manta** y *dos* mapas\n- nada más\n\n1. subir\n2. mirar\n3. bajar con cuidado\n\n";
        $t .= "```\nif (\$a < $i && \$b) { echo \"hola\"; }\n```\n\nFin de la parte $i, con un corchete [suelto y una comilla ` sola.\n\n";
    }
    return $t;
}

/* ---------- 3. Planificador de tareas con dependencias y prioridad ---------- */
class Tarea
{
    public array $siguientes = [];
    public int $pendientes = 0;
    public ?int $inicio = null;
    public ?int $fin = null;

    public function __construct(public string $nombre, public int $prioridad, public int $duracion)
    {
    }
}

class ColaTareas
{
    private array $monton = [];

    public function mete(Tarea $t): void
    {
        $i = count($this->monton);
        $this->monton[] = $t;
        while ($i > 0) {
            $padre = intdiv($i - 1, 2);
            if (!$this->antes($this->monton[$i], $this->monton[$padre])) {
                break;
            }
            [$this->monton[$i], $this->monton[$padre]] = [$this->monton[$padre], $this->monton[$i]];
            $i = $padre;
        }
    }

    public function saca(): ?Tarea
    {
        if (!$this->monton) {
            return null;
        }
        $primera = $this->monton[0];
        $ultima = array_pop($this->monton);
        $n = count($this->monton);
        if ($n > 0) {
            $this->monton[0] = $ultima;
            $i = 0;
            while (true) {
                $menor = $i;
                foreach ([2 * $i + 1, 2 * $i + 2] as $hijo) {
                    if ($hijo < $n && $this->antes($this->monton[$hijo], $this->monton[$menor])) {
                        $menor = $hijo;
                    }
                }
                if ($menor === $i) {
                    break;
                }
                $tmp = $this->monton[$i];
                $this->monton[$i] = $this->monton[$menor];
                $this->monton[$menor] = $tmp;
                $i = $menor;
            }
        }
        return $primera;
    }

    public function vacia(): bool
    {
        return count($this->monton) === 0;
    }

    private function antes(Tarea $a, Tarea $b): bool
    {
        if ($a->prioridad !== $b->prioridad) {
            return $a->prioridad > $b->prioridad;
        }
        return strcmp($a->nombre, $b->nombre) < 0;
    }
}

function planifica_tareas(int $cuantas, int $obreros): array
{
    $s = new Semilla(5);
    $tareas = [];
    for ($i = 0; $i < $cuantas; $i++) {
        $t = new Tarea("tarea-$i", $s->entre(1, 9), $s->entre(2, 40));
        for ($k = $s->entre(0, 3); $k > 0 && $i > 0; $k--) {
            $previa = $tareas[$s->entre(max(0, $i - 60), $i - 1)];
            $previa->siguientes[] = $t;
            $t->pendientes++;
        }
        $tareas[] = $t;
    }

    $cola = new ColaTareas();
    foreach ($tareas as $t) {
        if ($t->pendientes === 0) {
            $cola->mete($t);
        }
    }
    $ocupados = array_fill(0, $obreros, null);
    $reloj = 0;
    $orden = [];
    $parado = 0;
    while (count($orden) < $cuantas) {
        foreach ($ocupados as $i => $t) {
            if ($t === null && !$cola->vacia()) {
                $nueva = $cola->saca();
                $nueva->inicio = $reloj;
                $nueva->fin = $reloj + $nueva->duracion;
                $ocupados[$i] = $nueva;
            }
        }
        $proximo = PHP_INT_MAX;
        foreach ($ocupados as $t) {
            if ($t === null) {
                $parado++;
            } elseif ($t->fin < $proximo) {
                $proximo = $t->fin;
            }
        }
        $reloj = $proximo;
        foreach ($ocupados as $i => $t) {
            if ($t !== null && $t->fin === $reloj) {
                $ocupados[$i] = null;
                $orden[] = $t->nombre . '@' . $t->inicio;
                foreach ($t->siguientes as $sig) {
                    if (--$sig->pendientes === 0) {
                        $cola->mete($sig);
                    }
                }
            }
        }
    }
    return [$reloj, $parado, md5(implode(',', $orden))];
}

/* ---------- 4. Calendario laboral ---------- */
function es_bisiesto(int $a): bool
{
    return ($a % 4 === 0 && $a % 100 !== 0) || $a % 400 === 0;
}

function dias_del_mes(int $a, int $m): int
{
    return match ($m) {
        2 => es_bisiesto($a) ? 29 : 28,
        4, 6, 9, 11 => 30,
        default => 31,
    };
}

function dia_de_semana(int $a, int $m, int $d): int
{
    static $t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if ($m < 3) {
        $a--;
    }
    return ($a + intdiv($a, 4) - intdiv($a, 100) + intdiv($a, 400) + $t[$m - 1] + $d) % 7;
}

function domingo_de_pascua(int $a): array
{
    $b = $a % 19;
    $c = intdiv($a, 100);
    $d = $a % 100;
    $e = intdiv($c, 4);
    $f = $c % 4;
    $g = intdiv($c + 8, 25);
    $h = intdiv($c - $g + 1, 3);
    $i = (19 * $b + $c - $e - $h + 15) % 30;
    $k = intdiv($d, 4);
    $l = (32 + 2 * $f + 2 * $k - $i - $d % 4) % 7;
    $m = intdiv($b + 11 * $i + 22 * $l, 451);
    $n = $i + $l - 7 * $m + 114;
    return [intdiv($n, 31), $n % 31 + 1];
}

function suma_dias(int $a, int $m, int $d, int $dias): array
{
    $d += $dias;
    while ($d < 1) {
        $m--;
        if ($m === 0) {
            $m = 12;
            $a--;
        }
        $d += dias_del_mes($a, $m);
    }
    while ($d > dias_del_mes($a, $m)) {
        $d -= dias_del_mes($a, $m);
        $m++;
        if ($m === 13) {
            $m = 1;
            $a++;
        }
    }
    return [$a, $m, $d];
}

function calendario_laboral(int $desde, int $hasta): array
{
    $fijos = ['01-01' => 'Año nuevo', '05-01' => 'Trabajo', '07-28' => 'Patria', '07-29' => 'Patria', '12-25' => 'Navidad'];
    $resumen = [];
    $texto = '';
    for ($a = $desde; $a <= $hasta; $a++) {
        $fiestas = $fijos;
        [$pm, $pd] = domingo_de_pascua($a);
        foreach ([-3 => 'Jueves santo', -2 => 'Viernes santo'] as $salto => $nombre) {
            [, $m, $d] = suma_dias($a, $pm, $pd, $salto);
            $fiestas[sprintf('%02d-%02d', $m, $d)] = $nombre;
        }
        $laborables = 0;
        $puentes = 0;
        for ($m = 1; $m <= 12; $m++) {
            $ultimo = dias_del_mes($a, $m);
            $pago = 0;
            for ($d = 1; $d <= $ultimo; $d++) {
                $clave = ($m < 10 ? '0' : '') . $m . '-' . ($d < 10 ? '0' : '') . $d;
                $semana = dia_de_semana($a, $m, $d);
                if (isset($fiestas[$clave])) {
                    if ($semana === 1 || $semana === 5) {
                        $puentes++;
                    }
                } elseif ($semana !== 0 && $semana !== 6) {
                    $laborables++;
                    $pago = $d;
                }
            }
            $texto .= "$a-$m:$pago ";
        }
        $resumen[$a] = $laborables * 10 + $puentes;
    }
    return [array_sum($resumen), max($resumen), md5($texto . implode(',', $resumen))];
}

/* ---------- 5. Enrutador de direcciones ---------- */
class RutaNoEncontrada extends RuntimeException
{
}

class Enrutador
{
    private array $raiz = ['hijos' => [], 'parametro' => null, 'accion' => []];
    private array $prefijos = [];

    public function grupo(string $prefijo, callable $define): void
    {
        $this->prefijos[] = $prefijo;
        $define($this);
        array_pop($this->prefijos);
    }

    public function ruta(string $metodo, string $patron, callable $accion): self
    {
        $trozos = explode('/', trim(implode('', $this->prefijos) . $patron, '/'));
        $nodo = &$this->raiz;
        foreach ($trozos as $trozo) {
            if ($trozo !== '' && $trozo[0] === '{') {
                $partes = explode(':', substr($trozo, 1, -1));
                if ($nodo['parametro'] === null) {
                    $nodo['parametro'] = ['nombre' => $partes[0], 'tipo' => $partes[1] ?? 'texto', 'nodo' => ['hijos' => [], 'parametro' => null, 'accion' => []]];
                }
                $nodo = &$nodo['parametro']['nodo'];
            } else {
                if (!isset($nodo['hijos'][$trozo])) {
                    $nodo['hijos'][$trozo] = ['hijos' => [], 'parametro' => null, 'accion' => []];
                }
                $nodo = &$nodo['hijos'][$trozo];
            }
        }
        $nodo['accion'][$metodo] = $accion;
        return $this;
    }

    public function atiende(string $metodo, string $url): string
    {
        $consulta = [];
        $corte = strpos($url, '?');
        if ($corte !== false) {
            foreach (explode('&', substr($url, $corte + 1)) as $par) {
                $kv = explode('=', $par, 2);
                $consulta[urldecode($kv[0])] = urldecode($kv[1] ?? '');
            }
            $url = substr($url, 0, $corte);
        }
        $nodo = $this->raiz;
        $parametros = [];
        foreach (explode('/', trim($url, '/')) as $trozo) {
            if (isset($nodo['hijos'][$trozo])) {
                $nodo = $nodo['hijos'][$trozo];
                continue;
            }
            $p = $nodo['parametro'];
            if ($p === null || !$this->encaja($p['tipo'], $trozo)) {
                throw new RutaNoEncontrada("404 $url");
            }
            $parametros[$p['nombre']] = $p['tipo'] === 'num' ? (int) $trozo : $trozo;
            $nodo = $p['nodo'];
        }
        if (!isset($nodo['accion'][$metodo])) {
            throw new RutaNoEncontrada(($nodo['accion'] ? '405 ' : '404 ') . $url);
        }
        return $nodo['accion'][$metodo]($parametros, $consulta);
    }

    private function encaja(string $tipo, string $valor): bool
    {
        switch ($tipo) {
            case 'num':
                return ctype_digit($valor);
            case 'slug':
                return preg_match('/^[a-z0-9-]+$/', $valor) === 1;
            default:
                return $valor !== '';
        }
    }
}

function atiende_peticiones(array $peticiones): array
{
    $e = new Enrutador();
    $e->ruta('GET', '/', fn($p, $q) => 'portada');
    $e->grupo('/tienda', function (Enrutador $e) {
        $e->ruta('GET', '/productos', fn($p, $q) => 'lista ' . ($q['pagina'] ?? 1) . ' ' . ($q['orden'] ?? 'nombre'))
            ->ruta('POST', '/productos', fn($p, $q) => 'crea')
            ->ruta('GET', '/productos/{id:num}', fn($p, $q) => 'producto ' . $p['id'])
            ->ruta('PUT', '/productos/{id:num}', fn($p, $q) => 'cambia ' . $p['id'])
            ->ruta('GET', '/productos/{id:num}/fotos/{foto:num}', fn($p, $q) => 'foto ' . ($p['id'] * 100 + $p['foto']));
    });
    $e->grupo('/blog', function (Enrutador $e) {
        $e->ruta('GET', '/{titulo:slug}', fn($p, $q) => 'entrada ' . strrev($p['titulo']));
        $e->ruta('POST', '/{titulo:slug}/comentarios', fn($p, $q) => 'comenta ' . $p['titulo']);
        $e->grupo('/autores', fn($e) => $e->ruta('GET', '/{autor}', fn($p, $q) => 'autor ' . strtoupper($p['autor'])));
    });
    $salidas = [];
    $fallos = 0;
    foreach ($peticiones as [$metodo, $url]) {
        try {
            $r = $e->atiende($metodo, $url);
        } catch (RutaNoEncontrada $x) {
            $r = $x->getMessage();
            $fallos++;
        }
        $salidas[] = $r;
    }
    return [count($salidas), $fallos, md5(implode("\n", $salidas))];
}

function peticiones_web(int $n): array
{
    $s = new Semilla(31);
    $r = [];
    for ($i = 0; $i < $n; $i++) {
        $id = $s->entre(1, 5000);
        $url = $s->uno(['/', '/tienda/productos', "/tienda/productos?pagina=$id&orden=precio+bajo", "/tienda/productos/$id", "/tienda/productos/$id/fotos/" . $id % 9, "/blog/entrada-numero-$id", "/blog/entrada-$id/comentarios", "/blog/autores/ana$id", "/nada/$id", '/tienda/productos/abc']);
        $r[] = [$s->uno(['GET', 'GET', 'GET', 'GET', 'GET', 'GET', 'POST', 'PUT']), $url];
    }
    return $r;
}

/* ---------- 6. Diferencias entre dos versiones de un texto ---------- */
function diferencias(array $a, array $b): array
{
    $n = count($a);
    $m = count($b);
    $v = [1 => 0];
    $historia = [];
    for ($d = 0; $d <= $n + $m; $d++) {
        $historia[] = $v;
        for ($k = -$d; $k <= $d; $k += 2) {
            if ($k === -$d || ($k !== $d && $v[$k - 1] < $v[$k + 1])) {
                $x = $v[$k + 1];
            } else {
                $x = $v[$k - 1] + 1;
            }
            $y = $x - $k;
            while ($x < $n && $y < $m && $a[$x] === $b[$y]) {
                $x++;
                $y++;
            }
            $v[$k] = $x;
            if ($x >= $n && $y >= $m) {
                break 2;
            }
        }
    }

    $cambios = [];
    $x = $n;
    $y = $m;
    for ($d = count($historia) - 1; $d >= 0; $d--) {
        $v = $historia[$d];
        $k = $x - $y;
        if ($k === -$d || ($k !== $d && $v[$k - 1] < $v[$k + 1])) {
            $previo = $k + 1;
        } else {
            $previo = $k - 1;
        }
        $px = $v[$previo];
        $py = $px - $previo;
        while ($x > $px && $y > $py && $x > 0 && $y > 0) {
            $x--;
            $y--;
            $cambios[] = [' ', $a[$x]];
        }
        if ($d > 0) {
            if ($x === $px) {
                $cambios[] = ['+', $b[$y - 1]];
            } else {
                $cambios[] = ['-', $a[$x - 1]];
            }
        }
        $x = $px;
        $y = $py;
    }
    return array_reverse($cambios);
}

function parche(array $cambios, int $contexto = 2): string
{
    $mostrar = [];
    foreach ($cambios as $i => $c) {
        if ($c[0] !== ' ') {
            for ($j = max(0, $i - $contexto); $j <= min(count($cambios) - 1, $i + $contexto); $j++) {
                $mostrar[$j] = true;
            }
        }
    }
    $salida = '';
    $la = $lb = 1;
    $abierto = false;
    foreach ($cambios as $i => [$signo, $linea]) {
        if (isset($mostrar[$i])) {
            if (!$abierto) {
                $salida .= "@@ -$la +$lb @@\n";
            }
            $salida .= $signo . $linea . "\n";
            $abierto = true;
        } else {
            $abierto = false;
        }
        if ($signo !== '+') {
            $la++;
        }
        if ($signo !== '-') {
            $lb++;
        }
    }
    return $salida;
}

function versiones_de_texto(int $lineas): array
{
    $s = new Semilla(99);
    $a = $b = [];
    for ($i = 0; $i < $lineas; $i++) {
        $linea = 'linea ' . $s->entre(1, 40) . ' de ' . $s->uno(['norte', 'sur', 'este', 'oeste']);
        $a[] = $linea;
        $suerte = $s->entre(1, 20);
        if ($suerte === 1) {
            $b[] = $linea . ' (corregida)';
        } elseif ($suerte === 2) {
            $b[] = $linea;
            $b[] = "nueva $i";
        } elseif ($suerte !== 3) {
            $b[] = $linea;
        }
    }
    return [$a, $b];
}

/* ---------- 7. Matriz dispersa ---------- */
class MatrizDispersa
{
    private array $filas = [];

    public function __construct(private int $alto, private int $ancho)
    {
    }

    public function pon(int $f, int $c, float $v): void
    {
        if ($v == 0.0) {
            unset($this->filas[$f][$c]);
            if (empty($this->filas[$f])) {
                unset($this->filas[$f]);
            }
            return;
        }
        $this->filas[$f][$c] = $v;
    }

    public function dame(int $f, int $c): float
    {
        return $this->filas[$f][$c] ?? 0.0;
    }

    public function traspuesta(): MatrizDispersa
    {
        $r = new MatrizDispersa($this->ancho, $this->alto);
        foreach ($this->filas as $f => $fila) {
            foreach ($fila as $c => $v) {
                $r->pon($c, $f, $v);
            }
        }
        return $r;
    }

    public function por(MatrizDispersa $otra): MatrizDispersa
    {
        if ($this->ancho !== $otra->alto) {
            throw new InvalidArgumentException('tamaños incompatibles');
        }
        $r = new MatrizDispersa($this->alto, $otra->ancho);
        foreach ($this->filas as $f => $fila) {
            $suma = [];
            foreach ($fila as $k => $v) {
                foreach ($otra->filas[$k] ?? [] as $c => $w) {
                    $suma[$c] = ($suma[$c] ?? 0.0) + $v * $w;
                }
            }
            foreach ($suma as $c => $v) {
                $r->pon($f, $c, $v);
            }
        }
        return $r;
    }

    public function porVector(array $x): array
    {
        $y = array_fill(0, $this->alto, 0.0);
        foreach ($this->filas as $f => $fila) {
            $s = 0.0;
            foreach ($fila as $c => $v) {
                $s += $v * $x[$c];
            }
            $y[$f] = $s;
        }
        return $y;
    }

    public function cuantos(): int
    {
        return array_sum(array_map('count', $this->filas));
    }
}

function prueba_dispersa(int $n, int $porFila): array
{
    $s = new Semilla(404);
    $m = new MatrizDispersa($n, $n);
    for ($f = 0; $f < $n; $f++) {
        for ($i = 0; $i < $porFila; $i++) {
            $m->pon($f, $s->entre(0, $n - 1), $s->entre(-8, 8) / 4);
        }
    }
    $p = $m->por($m->traspuesta());
    $x = array_fill(0, $n, 1.0);
    for ($i = 0; $i < 12; $i++) {
        $x = $p->porVector($x);
        $mayor = 0.0;
        foreach ($x as $v) {
            $mayor = max($mayor, abs($v));
        }
        foreach ($x as &$v) {
            $v /= $mayor;
        }
        unset($v);
    }
    return [$p->cuantos(), round($mayor, 6), round(array_sum($x), 6), $p->dame(3, 3)];
}

/* ---------- 8. Vida de los pedidos ---------- */
enum EstadoPedido: string
{
    case Nuevo = 'nuevo';
    case Pagado = 'pagado';
    case Enviado = 'enviado';
    case Entregado = 'entregado';
    case Devuelto = 'devuelto';
    case Anulado = 'anulado';

    public function siguiente(string $suceso): ?self
    {
        return match ([$this, $suceso]) {
            [self::Nuevo, 'pagar'] => self::Pagado,
            [self::Nuevo, 'anular'], [self::Pagado, 'anular'] => self::Anulado,
            [self::Pagado, 'enviar'] => self::Enviado,
            [self::Enviado, 'entregar'] => self::Entregado,
            [self::Enviado, 'devolver'], [self::Entregado, 'devolver'] => self::Devuelto,
            default => null,
        };
    }

    public function final(): bool
    {
        return $this === self::Devuelto || $this === self::Anulado;
    }
}

class Pedido
{
    public EstadoPedido $estado = EstadoPedido::Nuevo;
    public array $historial = [];

    public function __construct(public readonly int $id, public int $importe)
    {
    }

    public function aplica(string $suceso, int $momento): void
    {
        $nuevo = $this->estado->siguiente($suceso);
        if ($nuevo === null) {
            throw new DomainException("{$this->estado->value} no admite $suceso");
        }
        $this->historial[] = [$momento, $this->estado->value, $nuevo->value];
        $this->estado = $nuevo;
    }
}

class GestorPedidos
{
    /** @var Pedido[] */
    private array $pedidos = [];
    private array $oyentes = [];
    public array $rechazos = [];

    public function al(EstadoPedido $estado, callable $f): void
    {
        $this->oyentes[$estado->value][] = $f;
    }

    public function procesa(array $sucesos): void
    {
        foreach ($sucesos as $momento => [$id, $suceso, $importe]) {
            if (!isset($this->pedidos[$id])) {
                $this->pedidos[$id] = new Pedido($id, $importe);
            }
            $pedido = $this->pedidos[$id];
            if ($pedido->estado->final()) {
                $this->pedidos[$id] = new Pedido($id, $importe);
                continue;
            }
            try {
                $pedido->aplica($suceso, $momento);
            } catch (DomainException $e) {
                $motivo = $e->getMessage();
                $this->rechazos[$motivo] = ($this->rechazos[$motivo] ?? 0) + 1;
                continue;
            }
            foreach ($this->oyentes[$pedido->estado->value] ?? [] as $f) {
                $f($pedido);
            }
        }
    }

    public function resumen(): array
    {
        $r = [];
        foreach ($this->pedidos as $p) {
            $r[$p->estado->value] ??= ['cuantos' => 0, 'importe' => 0, 'pasos' => 0];
            $r[$p->estado->value]['cuantos']++;
            $r[$p->estado->value]['importe'] += $p->importe;
            $r[$p->estado->value]['pasos'] += count($p->historial);
        }
        ksort($r);
        return $r;
    }
}

function vida_de_pedidos(array $sucesos): array
{
    $caja = 0;
    $avisos = [];
    $g = new GestorPedidos();
    $g->al(EstadoPedido::Pagado, function (Pedido $p) use (&$caja) {
        $caja += $p->importe;
    });
    $g->al(EstadoPedido::Devuelto, function (Pedido $p) use (&$caja, &$avisos) {
        $caja -= $p->importe;
        $avisos[] = "devolver {$p->importe} del pedido {$p->id}";
    });
    $g->al(EstadoPedido::Anulado, function (Pedido $p) use (&$caja) {
        if (count($p->historial) > 1) {
            $caja -= intdiv($p->importe * 9, 10);
        }
    });
    $g->procesa($sucesos);
    ksort($g->rechazos);
    return [$caja, count($avisos), md5(implode("\n", $avisos)), $g->resumen(), array_sum($g->rechazos), count($g->rechazos)];
}

/* ---------- 9. Hoja de cálculo con fórmulas ---------- */
class ErrorFormula extends Exception
{
}

class HojaCalculo
{
    private array $celdas = [];
    private array $valores = [];
    private array $enCurso = [];
    private array $piezas;
    private int $pos;

    public function pon(string $celda, string $contenido): void
    {
        if ($contenido !== '' && $contenido[0] === '=') {
            $this->celdas[$celda] = $this->analiza(substr($contenido, 1));
        } else {
            $this->celdas[$celda] = ['num', (float) $contenido];
        }
        $this->valores = [];
    }

    public function valor(string $celda): float
    {
        if (isset($this->valores[$celda])) {
            return $this->valores[$celda];
        }
        if (isset($this->enCurso[$celda])) {
            throw new ErrorFormula("ciclo en $celda");
        }
        if (!isset($this->celdas[$celda])) {
            return 0.0;
        }
        $this->enCurso[$celda] = true;
        try {
            $v = $this->evalua($this->celdas[$celda]);
        } finally {
            unset($this->enCurso[$celda]);
        }
        return $this->valores[$celda] = $v;
    }

    private function analiza(string $texto): array
    {
        preg_match_all('/\d+(?:\.\d+)?|[A-Z]+\d+|[A-Z]+|<=|>=|<>|[-+*\/^()<>=:;]/', $texto, $m);
        $this->piezas = $m[0];
        $this->pos = 0;
        $arbol = $this->comparacion();
        if ($this->pos < count($this->piezas)) {
            throw new ErrorFormula('sobra ' . $this->piezas[$this->pos]);
        }
        return $arbol;
    }

    private function mira(): string
    {
        return $this->piezas[$this->pos] ?? '';
    }

    private function exige(string $pieza): void
    {
        if ($this->mira() !== $pieza) {
            throw new ErrorFormula("falta $pieza");
        }
        $this->pos++;
    }

    private function comparacion(): array
    {
        $izq = $this->suma();
        if (in_array($this->mira(), ['<', '>', '<=', '>=', '=', '<>'], true)) {
            $op = $this->piezas[$this->pos++];
            return ['op', $op, $izq, $this->suma()];
        }
        return $izq;
    }

    private function suma(): array
    {
        $izq = $this->producto();
        while ($this->mira() === '+' || $this->mira() === '-') {
            $op = $this->piezas[$this->pos++];
            $izq = ['op', $op, $izq, $this->producto()];
        }
        return $izq;
    }

    private function producto(): array
    {
        $izq = $this->potencia();
        while ($this->mira() === '*' || $this->mira() === '/') {
            $op = $this->piezas[$this->pos++];
            $izq = ['op', $op, $izq, $this->potencia()];
        }
        return $izq;
    }

    private function potencia(): array
    {
        $base = $this->atomo();
        if ($this->mira() === '^') {
            $this->pos++;
            return ['op', '^', $base, $this->potencia()];
        }
        return $base;
    }

    private function atomo(): array
    {
        $p = $this->mira();
        $this->pos++;
        if ($p === '-') {
            return ['neg', $this->atomo()];
        }
        if ($p === '(') {
            $dentro = $this->comparacion();
            $this->exige(')');
            return $dentro;
        }
        if ($p === '') {
            throw new ErrorFormula('fórmula incompleta');
        }
        if (ctype_digit($p[0])) {
            return ['num', (float) $p];
        }
        if (ctype_alpha($p)) {
            $this->exige('(');
            $args = [];
            while ($this->mira() !== ')') {
                $args[] = $this->comparacion();
                if ($this->mira() === ';') {
                    $this->pos++;
                }
            }
            $this->pos++;
            return ['fun', $p, $args];
        }
        if ($this->mira() === ':') {
            $this->pos++;
            return ['rango', $p, $this->piezas[$this->pos++]];
        }
        return ['celda', $p];
    }

    private function evalua(array $n): float
    {
        switch ($n[0]) {
            case 'num':
                return $n[1];
            case 'celda':
                return $this->valor($n[1]);
            case 'neg':
                return -$this->evalua($n[1]);
            case 'op':
                $a = $this->evalua($n[2]);
                $b = $this->evalua($n[3]);
                switch ($n[1]) {
                    case '+': return $a + $b;
                    case '-': return $a - $b;
                    case '*': return $a * $b;
                    case '/':
                        if ($b == 0) {
                            throw new ErrorFormula('división por cero');
                        }
                        return $a / $b;
                    case '^': return $a ** $b;
                    case '<': return $a < $b ? 1.0 : 0.0;
                    case '>': return $a > $b ? 1.0 : 0.0;
                    case '<=': return $a <= $b ? 1.0 : 0.0;
                    case '>=': return $a >= $b ? 1.0 : 0.0;
                    case '=': return $a == $b ? 1.0 : 0.0;
                    default: return $a != $b ? 1.0 : 0.0;
                }
            case 'fun':
                if ($n[1] === 'SI') {
                    return $this->evalua($n[2][0]) != 0 ? $this->evalua($n[2][1]) : $this->evalua($n[2][2]);
                }
                $lista = [];
                foreach ($n[2] as $arg) {
                    if ($arg[0] === 'rango') {
                        foreach ($this->rango($arg[1], $arg[2]) as $v) {
                            $lista[] = $v;
                        }
                    } else {
                        $lista[] = $this->evalua($arg);
                    }
                }
                return (float) match ($n[1]) {
                    'SUMA' => array_sum($lista),
                    'MEDIA' => array_sum($lista) / count($lista),
                    'MAX' => max($lista),
                    'MIN' => min($lista),
                    default => throw new ErrorFormula("función {$n[1]} desconocida"),
                };
        }
        throw new ErrorFormula('rango fuera de función');
    }

    private function rango(string $de, string $a): array
    {
        $r = [];
        $filaA = (int) substr($a, 1);
        for ($c = ord($de[0]); $c <= ord($a[0]); $c++) {
            for ($f = (int) substr($de, 1); $f <= $filaA; $f++) {
                $r[] = $this->valor(chr($c) . $f);
            }
        }
        return $r;
    }
}

function calcula_hoja(int $filas): array
{
    $h = new HojaCalculo();
    for ($f = 1; $f <= $filas; $f++) {
        $ant = $f - 1;
        $h->pon("A$f", (string) ($f * 37 % 101));
        $h->pon("B$f", (string) ($f * 53 % 89 / 4));
        $h->pon("C$f", "=A$f*B$f+(A$f-B$f)^2/10");
        $h->pon("D$f", "=SI(C$f>150;C$f*0.9;C$f+5)");
        $h->pon("E$f", $f === 1 ? '=D1' : "=E$ant/2+D$f-MIN(A$f;B$f;12)");
        $h->pon("F$f", '=MEDIA(A' . max(1, $f - 6) . ":B$f)+MAX(C" . max(1, $f - 3) . ":C$f)");
    }
    $h->pon('G1', "=SUMA(D1:F$filas)");
    $h->pon('G2', '=G3+1');
    $h->pon('G3', '=G2*2');
    $h->pon('G4', '=A1/(B1-B1)');
    $textos = [];
    for ($f = 1; $f <= $filas; $f++) {
        $textos[] = number_format($h->valor("E$f") + $h->valor("F$f"), 3, '.', '');
    }
    foreach (['G1', 'G2', 'G4'] as $c) {
        try {
            $textos[] = $c . '=' . round($h->valor($c), 4);
        } catch (ErrorFormula $e) {
            $textos[] = $c . '=' . $e->getMessage();
        }
    }
    return [end($textos), md5(implode('|', $textos))];
}

/* ---------- 10. Informe de ventas ---------- */
function importe(int $centimos): string
{
    $signo = $centimos < 0 ? '-' : '';
    $centimos = abs($centimos);
    $entero = (string) intdiv($centimos, 100);
    $grupos = '';
    while (strlen($entero) > 3) {
        $grupos = ',' . substr($entero, -3) . $grupos;
        $entero = substr($entero, 0, -3);
    }
    return $signo . $entero . $grupos . '.' . str_pad((string) ($centimos % 100), 2, '0', STR_PAD_LEFT);
}

function informe_de_ventas(array $ventas): string
{
    usort($ventas, function ($a, $b) {
        if ($a['zona'] !== $b['zona']) {
            return strcmp($a['zona'], $b['zona']);
        }
        if ($a['vendedor'] !== $b['vendedor']) {
            return strcmp($a['vendedor'], $b['vendedor']);
        }
        return $b['importe'] <=> $a['importe'] ?: $a['id'] <=> $b['id'];
    });

    $columnas = ['id' => 6, 'vendedor' => 12, 'articulo' => 18, 'unidades' => 8, 'importe' => 14];
    $regla = '+';
    $titulo = '|';
    foreach ($columnas as $c => $ancho) {
        $regla .= str_repeat('-', $ancho + 2) . '+';
        $titulo .= ' ' . str_pad(ucfirst($c), $ancho) . ' |';
    }

    $lineas = [];
    $zona = null;
    $subtotal = $total = 0;
    $enPagina = 0;
    $pagina = 1;
    $cierraZona = function () use (&$lineas, &$subtotal, &$zona, $regla) {
        $lineas[] = $regla;
        $lineas[] = str_pad("Subtotal $zona: " . importe($subtotal), strlen($regla), ' ', STR_PAD_LEFT);
        $subtotal = 0;
    };
    foreach ($ventas as $v) {
        if ($v['zona'] !== $zona) {
            if ($zona !== null) {
                $cierraZona();
            }
            $zona = $v['zona'];
            $lineas[] = '';
            $lineas[] = '== ' . strtoupper($zona) . ' ==';
            $lineas[] = $regla;
            $lineas[] = $titulo;
            $lineas[] = $regla;
        }
        $fila = '|';
        foreach ($columnas as $c => $ancho) {
            $valor = $c === 'importe' ? importe($v[$c]) : (string) $v[$c];
            if (strlen($valor) > $ancho) {
                $valor = substr($valor, 0, $ancho - 2) . '..';
            }
            $fila .= ' ' . str_pad($valor, $ancho, ' ', is_int($v[$c]) ? STR_PAD_LEFT : STR_PAD_RIGHT) . ' |';
        }
        $lineas[] = $fila;
        $subtotal += $v['importe'];
        $total += $v['importe'];
        if (++$enPagina === 50) {
            $lineas[] = sprintf('%s página %d %s', str_repeat('.', 20), $pagina++, str_repeat('.', 20));
            $enPagina = 0;
        }
    }
    if ($zona !== null) {
        $cierraZona();
    }
    $lineas[] = 'TOTAL ' . importe($total);
    return implode("\n", $lineas);
}

function ventas_de_ejemplo(int $n): array
{
    $s = new Semilla(1234);
    $r = [];
    for ($i = 1; $i <= $n; $i++) {
        $r[] = [
            'id' => $i,
            'zona' => $s->uno(['Norte', 'Sur', 'Centro', 'Costa']),
            'vendedor' => $s->uno(['Ana', 'Bruno', 'Carla', 'Diego', 'Elena', 'Maximiliano José']),
            'articulo' => $s->uno(['Mesa plegable', 'Silla', 'Lámpara de pie regulable', 'Estantería', 'Cama']),
            'unidades' => $s->entre(1, 40),
            'importe' => $s->entre(-20000, 900000),
        ];
    }
    return $r;
}

/* ---------- 11. Conversión de unidades ---------- */
class Conversor
{
    private array $enlaces = [];
    private array $sabidos = [];

    public function define(string $de, string $a, float $factor, float $suma = 0.0): void
    {
        $this->enlaces[$de][$a] = [$factor, $suma];
        $this->enlaces[$a][$de] = [1 / $factor, -$suma / $factor];
    }

    public function convierte(float $valor, string $de, string $a): float
    {
        [$factor, $suma] = $this->camino($de, $a);
        return $valor * $factor + $suma;
    }

    private function camino(string $de, string $a): array
    {
        if ($de === $a) {
            return [1.0, 0.0];
        }
        $clave = "$de>$a";
        if (isset($this->sabidos[$clave])) {
            return $this->sabidos[$clave];
        }
        $cola = [[$de, 1.0, 0.0]];
        $vistos = [$de => true];
        while ($cola) {
            [$unidad, $factor, $suma] = array_shift($cola);
            foreach ($this->enlaces[$unidad] ?? [] as $otra => [$f, $s]) {
                if (isset($vistos[$otra])) {
                    continue;
                }
                $vistos[$otra] = true;
                $paso = [$factor * $f, $suma * $f + $s];
                if ($otra === $a) {
                    return $this->sabidos[$clave] = $paso;
                }
                $cola[] = [$otra, $paso[0], $paso[1]];
            }
        }
        throw new InvalidArgumentException("no se puede pasar de $de a $a");
    }
}

function lee_medida(string $texto): array
{
    $i = 0;
    $n = strlen($texto);
    while ($i < $n && (ctype_digit($texto[$i]) || $texto[$i] === '.' || $texto[$i] === '-')) {
        $i++;
    }
    return [(float) substr($texto, 0, $i), trim(substr($texto, $i))];
}

function convierte_medidas(array $pedidos): array
{
    $c = new Conversor();
    $c->define('km', 'm', 1000);
    $c->define('m', 'cm', 100);
    $c->define('cm', 'mm', 10);
    $c->define('pulgada', 'cm', 2.54);
    $c->define('pie', 'pulgada', 12);
    $c->define('milla', 'pie', 5280);
    $c->define('kg', 'g', 1000);
    $c->define('libra', 'g', 453.59237);
    $c->define('onza', 'g', 28.349523125);
    $c->define('C', 'F', 1.8, 32);
    $c->define('C', 'K', 1, 273.15);
    $sumas = [];
    $malos = 0;
    $texto = '';
    foreach ($pedidos as $pedido) {
        [$medida, $destino] = explode(' -> ', $pedido);
        [$valor, $unidad] = lee_medida($medida);
        try {
            $r = $c->convierte($valor, $unidad, $destino);
        } catch (InvalidArgumentException) {
            $malos++;
            continue;
        }
        $sumas[$destino] = ($sumas[$destino] ?? 0) + $r;
        $texto .= round($r, 3) . $destino . ' ';
    }
    ksort($sumas);
    return [$malos, array_map(fn($v) => round($v, 2), $sumas), md5($texto)];
}

function medidas_de_ejemplo(int $n): array
{
    $s = new Semilla(8);
    $grupos = [['km', 'm', 'cm', 'mm', 'pulgada', 'pie', 'milla'], ['kg', 'g', 'libra', 'onza'], ['C', 'F', 'K']];
    $r = [];
    for ($i = 0; $i < $n; $i++) {
        $g = $s->uno($grupos);
        $destino = $s->entre(1, 25) === 1 ? 'litro' : $s->uno($g);
        $r[] = $s->entre(-50, 900) . '.' . $s->entre(0, 99) . ' ' . $s->uno($g) . ' -> ' . $destino;
    }
    return $r;
}

/* ---------- 12. Buscador con índice de palabras ---------- */
class Buscador
{
    private $indice = [];
    private $largos = [];
    private $vacias;

    public function __construct(array $vacias)
    {
        $this->vacias = array_flip($vacias);
    }

    private function palabras($texto)
    {
        $r = [];
        $actual = '';
        $texto = strtolower($texto) . ' ';
        $n = strlen($texto);
        for ($i = 0; $i < $n; $i++) {
            $c = $texto[$i];
            if (($c >= 'a' && $c <= 'z') || ($c >= '0' && $c <= '9')) {
                $actual .= $c;
            } elseif ($actual !== '') {
                if (!isset($this->vacias[$actual]) && strlen($actual) > 1) {
                    $r[] = $this->raiz($actual);
                }
                $actual = '';
            }
        }
        return $r;
    }

    private function raiz($p)
    {
        foreach (['ciones', 'mente', 'cion', 'es', 's'] as $fin) {
            if (strlen($p) > strlen($fin) + 3 && substr($p, -strlen($fin)) === $fin) {
                return substr($p, 0, -strlen($fin));
            }
        }
        return $p;
    }

    public function agrega($id, $texto)
    {
        $palabras = $this->palabras($texto);
        $this->largos[$id] = count($palabras);
        foreach ($palabras as $pos => $p) {
            $this->indice[$p][$id][] = $pos;
        }
    }

    public function busca($consulta, $limite = 5)
    {
        $puntos = [];
        $total = count($this->largos);
        foreach ($this->palabras($consulta) as $p) {
            if (!isset($this->indice[$p])) {
                continue;
            }
            $rareza = log(1 + $total / count($this->indice[$p]));
            foreach ($this->indice[$p] as $id => $posiciones) {
                $extra = $posiciones[0] < 5 ? 1.5 : 1;
                $puntos[$id] = ($puntos[$id] ?? 0) + $extra * $rareza * count($posiciones) / sqrt($this->largos[$id]);
            }
        }
        uksort($puntos, function ($a, $b) use ($puntos) {
            return $puntos[$b] <=> $puntos[$a] ?: $a <=> $b;
        });
        $r = [];
        foreach (array_slice($puntos, 0, $limite, true) as $id => $v) {
            $r[] = $id . ':' . round($v, 4);
        }
        return $r;
    }

    public function frecuentes($n)
    {
        $veces = [];
        foreach ($this->indice as $p => $docs) {
            $veces[$p] = 0;
            foreach ($docs as $posiciones) {
                $veces[$p] += count($posiciones);
            }
        }
        ksort($veces);
        arsort($veces);
        return array_slice($veces, 0, $n, true);
    }
}

function documentos_de_ejemplo(int $n): array
{
    $s = new Semilla(2024);
    $palabras = explode(' ', 'casa casas perro montaña camino caminos rapidamente el la de y en rio puente nacion naciones cancion libro libros ciudad mercado flores piedra lluvia viento sol luna estrella barco puerto tren estacion viaje viajes comida pan queso vino fiesta musica danza historia 1492 2024');
    $r = [];
    for ($i = 0; $i < $n; $i++) {
        $t = '';
        for ($k = $s->entre(20, 60); $k > 0; $k--) {
            $t .= $s->uno($palabras) . $s->uno([' ', ' ', ' ', ', ', '. ']);
        }
        $r["doc$i"] = ucfirst($t);
    }
    return $r;
}

/* ---------- 13. Movimientos de almacén por lotes ---------- */
function lee_movimientos(string $texto): Generator
{
    $inicio = 0;
    $numero = 0;
    while (($fin = strpos($texto, "\n", $inicio)) !== false) {
        $linea = substr($texto, $inicio, $fin - $inicio);
        $inicio = $fin + 1;
        $numero++;
        if ($linea === '' || $linea[0] === '#') {
            continue;
        }
        [$tipo, $producto, $cantidad, $precio] = explode(',', $linea);
        yield $numero => ['tipo' => $tipo, 'producto' => $producto, 'cantidad' => (int) $cantidad, 'precio' => (int) $precio];
    }
}

function solo(iterable $datos, callable $condicion): Generator
{
    foreach ($datos as $k => $d) {
        if ($condicion($d)) {
            yield $k => $d;
        }
    }
}

function en_grupos(iterable $datos, int $tam): Generator
{
    $grupo = [];
    foreach ($datos as $d) {
        $grupo[] = $d;
        if (count($grupo) === $tam) {
            yield $grupo;
            $grupo = [];
        }
    }
    if ($grupo) {
        yield $grupo;
    }
}

function despacha(array &$lotes, int $cantidad, int &$coste): int
{
    while ($cantidad > 0 && $lotes) {
        $lote = &$lotes[0];
        $toma = min($cantidad, $lote['quedan']);
        $lote['quedan'] -= $toma;
        $cantidad -= $toma;
        $coste += $toma * $lote['precio'];
        $agotado = $lote['quedan'] === 0;
        unset($lote);
        if ($agotado) {
            array_shift($lotes);
        }
    }
    return $cantidad;
}

function lleva_almacen(string $texto): array
{
    $almacen = [];
    $margen = $faltas = 0;
    $control = '';
    $validos = solo(lee_movimientos($texto), fn(array $m) => $m['cantidad'] > 0);
    foreach (en_grupos($validos, 100) as $n => $grupo) {
        foreach ($grupo as $m) {
            $p = $m['producto'];
            if (!isset($almacen[$p])) {
                $almacen[$p] = [];
            }
            if ($m['tipo'] === 'E') {
                $almacen[$p][] = ['quedan' => $m['cantidad'], 'precio' => $m['precio']];
            } else {
                $coste = 0;
                $sin = despacha($almacen[$p], $m['cantidad'], $coste);
                $faltas += $sin;
                $margen += ($m['cantidad'] - $sin) * $m['precio'] - $coste;
            }
        }
        $control .= "$n:$margen;";
    }
    ksort($almacen);
    $existencias = [];
    foreach ($almacen as $p => $lotes) {
        $existencias[$p] = array_sum(array_column($lotes, 'quedan'));
    }
    return [$margen, $faltas, md5($control), $existencias];
}

function movimientos_de_ejemplo(int $n): string
{
    $s = new Semilla(61);
    $t = "# tipo,producto,cantidad,precio\n";
    for ($i = 0; $i < $n; $i++) {
        $entra = $s->entre(0, 9) < 4;
        $t .= ($entra ? 'E' : 'S') . ',P' . $s->entre(1, 12) . ',' . ($entra ? $s->entre(0, 90) : $s->entre(0, 55)) . ',' . ($entra ? $s->entre(100, 300) : $s->entre(250, 500)) . "\n";
        if ($i % 500 === 499) {
            $t .= "\n# corte $i\n";
        }
    }
    return $t;
}

/* ---------- 14. Árbol de carpetas ---------- */
abstract class Entrada
{
    protected $padre = null;

    public function __construct(protected string $nombre)
    {
    }

    abstract public function tam(): int;

    public function nombre(): string
    {
        return $this->nombre;
    }

    public function ruta(): string
    {
        return $this->padre === null ? $this->nombre : $this->padre->ruta() . '/' . $this->nombre;
    }

    public function cuelgaDe(Carpeta $c): void
    {
        $this->padre = $c;
    }
}

class Fichero extends Entrada
{
    public function __construct(string $nombre, private int $bytes)
    {
        parent::__construct($nombre);
    }

    public function tam(): int
    {
        return $this->bytes;
    }

    public function extension(): string
    {
        $punto = strrpos($this->nombre, '.');
        return $punto === false ? '' : substr($this->nombre, $punto + 1);
    }
}

class Carpeta extends Entrada implements IteratorAggregate, Countable
{
    private array $entradas = [];

    public function tam(): int
    {
        $s = 0;
        foreach ($this->entradas as $e) {
            $s += $e->tam();
        }
        return $s;
    }

    public function carpeta(string $nombre): Carpeta
    {
        if (!isset($this->entradas[$nombre])) {
            $this->agrega(new Carpeta($nombre));
        }
        return $this->entradas[$nombre];
    }

    public function agrega(Entrada $e): void
    {
        $e->cuelgaDe($this);
        $this->entradas[$e->nombre()] = $e;
    }

    public function count(): int
    {
        return count($this->entradas);
    }

    public function getIterator(): Iterator
    {
        return new ArrayIterator($this->entradas);
    }

    public function ordena(): void
    {
        uasort($this->entradas, function (Entrada $a, Entrada $b) {
            $ca = $a instanceof Carpeta;
            $cb = $b instanceof Carpeta;
            if ($ca !== $cb) {
                return $ca ? -1 : 1;
            }
            return strnatcmp($a->nombre(), $b->nombre());
        });
        foreach ($this->entradas as $e) {
            if ($e instanceof Carpeta) {
                $e->ordena();
            }
        }
    }
}

function tam_legible(int $bytes): string
{
    $unidades = ['B', 'KB', 'MB', 'GB'];
    $i = 0;
    $v = $bytes;
    while ($v >= 1024 && $i < count($unidades) - 1) {
        $v /= 1024;
        $i++;
    }
    return ($i === 0 ? $v : number_format($v, 1)) . ' ' . $unidades[$i];
}

function dibuja_carpeta(Carpeta $c, string $margen, array &$lineas, array &$tipos): void
{
    $quedan = count($c);
    foreach ($c as $nombre => $e) {
        $ultimo = --$quedan === 0;
        $lineas[] = $margen . ($ultimo ? '`-- ' : '|-- ') . $nombre . ' (' . tam_legible($e->tam()) . ')';
        if ($e instanceof Carpeta) {
            dibuja_carpeta($e, $margen . ($ultimo ? '    ' : '|   '), $lineas, $tipos);
        } elseif ($e instanceof Fichero) {
            $x = $e->extension();
            if (!isset($tipos[$x])) {
                $tipos[$x] = ['cuantos' => 0, 'bytes' => 0, 'mayor' => null];
            }
            $t = &$tipos[$x];
            $t['cuantos']++;
            $t['bytes'] += $e->tam();
            if ($t['mayor'] === null || $e->tam() > $t['mayor'][1]) {
                $t['mayor'] = [$e->ruta(), $e->tam()];
            }
            unset($t);
        }
    }
}

function arbol_de_carpetas(array $listado): array
{
    $raiz = new Carpeta('proyecto');
    foreach ($listado as $ruta => $bytes) {
        $trozos = explode('/', $ruta);
        $fichero = array_pop($trozos);
        $c = $raiz;
        foreach ($trozos as $t) {
            $c = $c->carpeta($t);
        }
        $c->agrega(new Fichero($fichero, $bytes));
    }
    $raiz->ordena();
    $lineas = [$raiz->nombre() . ' (' . tam_legible($raiz->tam()) . ')'];
    $tipos = [];
    dibuja_carpeta($raiz, '', $lineas, $tipos);
    ksort($tipos);
    return [count($lineas), $tipos, md5(implode("\n", $lineas))];
}

function listado_de_ejemplo(int $n): array
{
    $s = new Semilla(515);
    $r = [];
    for ($i = 0; $i < $n; $i++) {
        $ruta = '';
        for ($k = $s->entre(0, 4); $k > 0; $k--) {
            $ruta .= $s->uno(['src', 'docs', 'img', 'lib', 'test', 'v1', 'v2', 'v10']) . '/';
        }
        $r[$ruta . 'f' . $s->entre(1, 400) . $s->uno(['.php', '.txt', '.png', '.css', ''])] = $s->entre(10, 3000000);
    }
    return $r;
}

/* ---------- Casos ---------- */
$casos = [
    'clientes' => function () {
        static $lineas;
        $lineas ??= filas_de_clientes(1400);
        $i = new ImportadorClientes();
        $i->importar($lineas);
        return [count($i->clientes), array_map('count', $i->errores), md5(serialize([$i->clientes, $i->errores]))];
    },
    'notas' => function () {
        static $texto;
        $texto ??= nota_de_ejemplo(130);
        return md5((new ConversorNotas())->convertir($texto));
    },
    'tareas' => fn() => planifica_tareas(1000, 6),
    'calendario' => fn() => calendario_laboral(1995, 2036),
    'enrutador' => function () {
        static $p;
        $p ??= peticiones_web(3200);
        return atiende_peticiones($p);
    },
    'diferencias' => function () {
        static $v;
        $v ??= versiones_de_texto(1100);
        $c = diferencias($v[0], $v[1]);
        return [count($c), md5(parche($c))];
    },
    'dispersa' => fn() => prueba_dispersa(260, 7),
    'pedidos' => function () {
        static $sucesos;
        if (!$sucesos) {
            $s = new Semilla(17);
            for ($i = 0; $i < 3400; $i++) {
                $sucesos[] = [$s->entre(1, 320), $s->uno(['pagar', 'pagar', 'enviar', 'enviar', 'entregar', 'devolver', 'anular']), $s->entre(500, 90000)];
            }
        }
        return vida_de_pedidos($sucesos);
    },
    'hoja' => fn() => calcula_hoja(130),
    'informe' => function () {
        static $v;
        $v ??= ventas_de_ejemplo(2200);
        return md5(informe_de_ventas($v));
    },
    'unidades' => function () {
        static $m;
        $m ??= medidas_de_ejemplo(3200);
        return convierte_medidas($m);
    },
    'buscador' => function () {
        static $docs;
        $docs ??= documentos_de_ejemplo(130);
        $b = new Buscador(['el', 'la', 'de', 'y', 'en']);
        foreach ($docs as $id => $texto) {
            $b->agrega($id, $texto);
        }
        $r = [];
        foreach (['casas del puerto', 'viaje en tren', 'canciones y musica', 'pan queso vino', '1492 historia', 'nada'] as $q) {
            $r[$q] = $b->busca($q);
        }
        return [$r, $b->frecuentes(6)];
    },
    'almacen' => function () {
        static $texto;
        $texto ??= movimientos_de_ejemplo(5500);
        return lleva_almacen($texto);
    },
    'carpetas' => function () {
        static $l;
        $l ??= listado_de_ejemplo(1100);
        return arbol_de_carpetas($l);
    },
];
require __DIR__ . '/mide_caso.php';
