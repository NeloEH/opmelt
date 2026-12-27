<?php
/* tarde.php: un bucle que primero se usa poco y muy espaciado, y luego mucho. Mide en stderr la segunda parte: descartarlo por la primera seria perderla. */
class Suma { public int $s = 0; function da(int $n): int { $this->s = 7; for ($i = 0; $i < $n; $i++) $this->s = ($this->s * 31 + $i) & 0xffffff; return $this->s; } }
function todo(): void {
	$o = new Suma; $x = 0; for ($i = 0; $i < 250; $i++) { $x ^= $o->da(3); $x ^= strlen(md5(str_repeat("$x", 20000))); }
	$t = hrtime(true); for ($i = 0; $i < 20; $i++) $x = ($x * 3 ^ $o->da(500000 + $i)) & 0xffffff; fprintf(STDERR, "%.1f ms\n", (hrtime(true) - $t) / 1e6); echo $x, "\n";
}
todo();
