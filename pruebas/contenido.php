<?php // drush scr: contenido de prueba
use Drupal\node\Entity\Node; use Drupal\taxonomy\Entity\Term; use Drupal\comment\Entity\Comment; use Drupal\user\Entity\Role;
mt_srand(7); $pal = explode(' ', 'camino piedra lluvia montaña río verde antiguo mercado tejido luz noche tren valle altura maíz fiesta danza ciudad ruina cielo pueblo historia café plaza niño canción');
$txt = fn($n) => ucfirst(implode(' ', array_map(fn() => $pal[mt_rand(0, count($pal) - 1)], range(1, $n))));
Role::load('anonymous')->grantPermission('access content')->grantPermission('access comments')->save();
$t = []; foreach (['Viajes', 'Cocina', 'Historia', 'Naturaleza', 'Arte'] as $n) { $x = Term::create(['vid' => 'tags', 'name' => $n]); $x->save(); $t[] = $x->id(); }
for ($i = 1; $i <= 60; $i++) {
  $b = ''; for ($p = 0; $p < 6; $p++) $b .= '<h2>' . $txt(4) . '</h2><p>' . $txt(70) . ' <a href="/node/' . mt_rand(1, 60) . '">' . $txt(2) . '</a>.</p><ul><li>' . $txt(5) . '</li><li>' . $txt(6) . '</li></ul>';
  $n = Node::create(['type' => $i % 6 ? 'article' : 'page', 'title' => $txt(5) . " $i", 'uid' => 1, 'promote' => 1, 'created' => 1760000000 + $i * 3600, 'body' => ['value' => $b, 'format' => 'basic_html']] + ($i % 6 ? ['field_tags' => [$t[$i % 5], $t[($i + 2) % 5]]] : []));
  $n->save();
  if ($i % 6) for ($c = 0; $c < 4; $c++) Comment::create(['entity_type' => 'node', 'entity_id' => $n->id(), 'field_name' => 'comment', 'uid' => 1, 'comment_type' => 'comment', 'subject' => $txt(3), 'comment_body' => ['value' => $txt(20), 'format' => 'basic_html'], 'status' => 1])->save();
}
\Drupal::configFactory()->getEditable('system.site')->set('page.front', '/node')->save(); drupal_flush_all_caches(); echo "listo\n";
