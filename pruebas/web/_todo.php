<?php // Pide a opcache que guarde todos los PHP de una carpeta (para grabarlos).
set_time_limit(0); $n = $m = 0;
$it = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($_GET['d'], FilesystemIterator::SKIP_DOTS));
foreach ($it as $f) { $p = $f->getPathname();
  if (!preg_match('/\.(php|inc|module|theme|install|engine|profile)$/', $p) || preg_match('~/(tests?|Tests?|fixtures|\.git)/~', $p)) continue;
  try { @opcache_compile_file($p) ? $n++ : $m++; } catch (Throwable $e) { $m++; } }
echo "$n compilados, $m no\n";
