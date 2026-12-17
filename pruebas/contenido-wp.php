<?php mt_srand(7); $pal = explode(' ', 'camino piedra lluvia montaña río verde antiguo mercado tejido luz noche tren valle altura maíz fiesta danza ciudad ruina cielo pueblo historia café plaza niño canción');
$txt = fn($n) => ucfirst(implode(' ', array_map(fn() => $pal[mt_rand(0, count($pal) - 1)], range(1, $n)))); $cat = [];
foreach (['Viajes', 'Cocina', 'Historia', 'Naturaleza', 'Arte'] as $n) $cat[] = wp_create_category($n);
for ($i = 1; $i <= 60; $i++) { $b = ''; for ($p = 0; $p < 6; $p++) $b .= "<!-- wp:heading -->\n<h2 class=\"wp-block-heading\">" . $txt(4) . "</h2>\n<!-- /wp:heading -->\n<!-- wp:paragraph -->\n<p>" . $txt(70) . "</p>\n<!-- /wp:paragraph -->\n<!-- wp:list -->\n<ul class=\"wp-block-list\"><!-- wp:list-item -->\n<li>" . $txt(5) . "</li>\n<!-- /wp:list-item --></ul>\n<!-- /wp:list -->\n";
  $id = wp_insert_post(['post_title' => $txt(5) . " $i", 'post_content' => $b, 'post_status' => 'publish', 'post_type' => $i % 6 ? 'post' : 'page', 'post_author' => 1, 'post_category' => [$cat[$i % 5]], 'tags_input' => [$txt(1)], 'post_date' => date('Y-m-d H:i:s', 1760000000 + $i * 3600)]);
  if ($i % 6) for ($c = 0; $c < 4; $c++) wp_insert_comment(['comment_post_ID' => $id, 'comment_author' => 'Ana', 'comment_author_email' => 'ana@example.test', 'comment_content' => $txt(20), 'comment_approved' => 1]); }
echo "listo\n";
