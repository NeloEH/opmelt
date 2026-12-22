<?php
// Opmelt (medicion): cuantas clases tiene el mapa del autoloader que carga este servidor.
$l = require __DIR__ . "/autoload.php"; echo json_encode(["mapa" => count($l->getClassMap())]);
