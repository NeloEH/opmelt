# Opmelt

Experimental static recompiler for PHP 8.5. It turns the opcodes of an existing, unmodified application into native machine code ahead of time. Drupal 11.5 and WordPress 7.2 run on it and render the same pages.

**On a Linux VPS, stock PHP-FPM with the 0.3.0 extension and 2 MB memory pages used 2–4% less CPU on WordPress pages and 4–5% less on Drupal, with the same results** (three runs). It needs no change to the application, the PHP binary or the system. A tuned build of the PHP engine, used on its own, saved 4.7% and 6.1%. None of it comes from the native code. 2 MB pages are off by default and cost 5–6 MB more memory per PHP-FPM master. See [Performance](#performance). Do not use it in production.

**Native code pays off in programs with loops of their own.** On the same VPS, 16 small programs (primes, matrices, sorting, text, simulations) took 0.248 [0.246–0.250] of PHP's time on average, and 0.518 [0.514–0.523] of the time with PHP's own JIT. In the benchmark PHP's authors ship, `Zend/bench.php`, the average test took 0.286 [0.284–0.288] and 0.798 [0.791–0.804]. In everyday code the gain is modest and uneven: 14 programs written separately took 0.888 [0.880–0.893] of PHP's time on average, but five of them give nearly all of that gain, three were 2–9% slower than PHP, and PHP's JIT was faster in 12. Same output in every case. **Ordinary web pages gain nothing**: with the loops of Drupal and WordPress converted, their pages used 0.4–0.5% more CPU than with the extension alone (4.5% with 0.3.0) and the server 26% more memory, so do not use a native library there.

**If you built a native library with 0.3.0 or 0.3.1, build it again with 0.3.2.** Both could silently give wrong results in some programs that use references: a function that returns by reference (`function &f()`), used inside a native loop, could leave two copies of an array sharing an element, so changing one changed the other. 0.3.1 had more faults, with arrays, `foreach` and objects. The [changelog](CHANGELOG.md) lists them. The extension without a native library, which is the default, is not affected.

**New in 0.3.1:** with `--solo-bucles` loops are converted, plus some short functions that only calculate. Everything starts in PHP, and each loop moves to native code only if it repeats enough to be likely to pay off (an estimate: the two speeds are not compared); rows, strings, arrays and objects are now handled inside native loops, not only numbers.

**New in 0.3.0:** loops are converted with their numbers kept in machine registers; a [detector](#find-the-bottlenecks-of-any-php-site) shows where any PHP site spends its time and which loops are worth converting; 2 MB pages can be limited to OPcache's memory (`opmelt.paginas=opcache`), which keeps most of the saving for half the memory. Nothing in Opmelt is written for a particular application: Drupal and WordPress are the test sites.

## Timeline

![Timeline of Opmelt. 16 December 2026, 0.1.0: first recompiler, 64,734 functions of Drupal and WordPress converted. 17 December, 0.2.0: tuned PHP engine and 2 MB pages, 5–7% less CPU on a laptop. 21 December, 0.2.5: measured on a Linux VPS, the extension alone has no measurable CPU cost and the native library costs 2–3% more. 22 December, 0.2.6: installer for Ubuntu and Debian. 24 December, 0.3.0: 2 MB pages measured on stock PHP on the VPS, 4–5% less CPU on Drupal and 2–4% less on WordPress. 25 December, 0.3.0: loops as native code take 0.25 of PHP's time on 16 small programs, while web pages used 4.5% more CPU with them; and a bottleneck detector. 27 December, 0.3.1: each loop earns its native code; web pages used 0.3–0.4% more CPU instead of 4.5%, and 14 everyday programs took 0.88 of PHP's time. 28 December, 0.3.2: fixes for wrong results that had been published; PHP's own test suite gives the same results as plain PHP, 14,535 tests passed.](imagenes/timeline.svg)

The figures come from different machines and setups, so they do not add up. Every change is in [CHANGELOG.md](CHANGELOG.md) (in Spanish) and every measurement in [FINDINGS.md](FINDINGS.md).

## How it works

1. A Zend extension (`ext/`) records the final OPcache opcodes of every function.
2. A Rust program (`recomp/`) translates them to C, and gcc builds a shared library.
3. When a script is loaded, the extension computes a 128-bit fingerprint of each function. If the library has a native version, its handlers are replaced. Otherwise the function runs in the normal interpreter.

The Zend Engine is still there: internal functions, memory management and the less frequent opcodes are PHP's own. A change in the source code only makes the affected functions fall back to the interpreter until they are recompiled.

## Try it

Docker and an x86-64 machine are required. After the image is built, the second command took 7 minutes on a 12-thread laptop. Most of that is gcc.

```
docker compose up -d --build
docker compose exec taller bash /trabajo/docker/todo.sh
```

| | PHP | Native |
|---|---|---|
| Drupal | http://localhost:8601 | http://localhost:8602 |
| WordPress | http://localhost:8603 | http://localhost:8604 |

The user and password are `admin` / `admin`. Everything listens on 127.0.0.1 only. `todo.sh` converts the functions used by the test pages; `todo.sh todo` converts every PHP file of both sites and takes longer.

## Install on Ubuntu or Debian

The extension alone, on the PHP-FPM packages, like any other PHP extension. Tested in containers on Ubuntu 24.04 (PHP 8.5.13 from the Ondřej Surý PPA), with and without systemd, and on Debian 12 (8.5.14 from packages.sury.org) without systemd. It needs `php8.5-fpm`, `php8.5-cli` and `php8.5-dev`, and a PHP without threads (NTS) on x86-64.

```
git clone https://github.com/NeloEH/opmelt && cd opmelt
sudo bash instala/ubuntu.sh
```

Before touching anything it picks the pool from FPM's effective configuration (`php-fpm8.5 -tt`; the first pool, or `--pool name`), checks that the service runs with that configuration, and asks the pool for a test page over FastCGI, straight to its socket. The answer (PHP version, its php.ini and the Opmelt build, or none) is what it must see again if it has to undo. It stops without changing anything if FPM is not running, if the pool uses `chroot` or `open_basedir` or does not run `.php`, if there is an `opmelt.so`, `opmelt.ini` or `conf.d` entry and no record that it installed them, or if the `opmelt.so` it installed was changed later. An `opmelt.ini` edited by hand is expected (that is where `opmelt.lib` goes): installing again keeps it as it is.

Then it builds `opmelt.so` with `phpize`, installs it in PHP's extension directory, writes `/etc/php/8.5/mods-available/opmelt.ini` (`zend_extension=opmelt.so`) and enables it for FPM only (`phpenmod -s fpm`; the CLI is left alone). Before reloading it checks that `php-fpm8.5` loads the new build; after reloading it waits for the pool to answer with it. If anything fails or the script is interrupted before that, it puts back what was there (the previous version, or nothing), starts FPM again if it went down, and checks that the pool answers as before. If that cannot be confirmed, it says so and keeps its backup in `/var/lib/opmelt/respaldo`. `sudo bash instala/ubuntu.sh --quita` removes it: it waits for the pool to answer without Opmelt, deletes only the files it installed that are unchanged, and keeps an `opmelt.ini` edited by hand in `/var/lib/opmelt`.

With the default settings and no native library, Opmelt changes nothing: PHP runs as usual (on the Linux VPS above, with no measurable cost). `opmelt_info()` and `phpinfo()` show the version, the build and, if it turned itself off, why. Settings go in `opmelt.ini` and are read once by the FPM master, not per pool:

- `opmelt.lib`: absolute path of a native library (optional; worth it for programs with loops of their own, not for ordinary pages, see Performance). The file and every folder on its path must belong to root and not be writable by group or others, with no symbolic links. It must be an x86-64 ELF library with no RPATH or RUNPATH, built for the exact PHP version that is running. It must also declare no dependencies (`DT_NEEDED`), and its tables are checked before use: they lie inside the library with the right permissions (a table Opmelt writes to must stay out of the RELRO pages, which the loader makes read-only), the functions are sorted with their ids inside the table, and every entry point lies in its code section. PHP does not publish how many opcode handlers it has, so when a library is loaded Opmelt walks the combinations PHP itself uses to pick a handler and rejects any handler index above the highest one found (3492 on PHP 8.5.13, the same as PHP's source). This adds a fraction of a second to FPM's start, only when a library is set. The library is not used with the OPcache JIT, with `opcache.file_cache` or with a Zend observer (Xdebug, for example), and with OPcache off it is loaded but nothing is linked. Every rejection leaves a warning in the FPM log, or in the systemd journal (`journalctl -u php8.5-fpm`) when FPM runs under systemd (checked with the distributions' default error settings, where `display_startup_errors` is off), and its reason in `opmelt_info()`, and the pages are served by plain PHP. Its sha256 is shown in `opmelt_info()`. These checks are for trusted libraries; they do not make an arbitrary library safe.
- `opmelt.paginas`: `2m` (OPcache and PHP's code in 2 MB pages), `opcache` (only OPcache), `texto` (only the code) or `4k` (off, the default); any other value gives a warning and stays at 4 KB. See Performance.
- `opmelt.graba`, `opmelt.falta`, `opmelt.enlaza`, `opmelt.muestrea`: for measuring.
- A setting in php.ini or `-d`, even an empty one, wins over the matching `NATIVO_*` environment variable. Since 0.3.0 the settings are read from php.ini without being registered as INI entries (WordPress copies every INI entry into each request's memory): `ini_get('opmelt.…')` returns false and they are not in `ini_get_all()`; `phpinfo()` and `opmelt_info()` show them. `php_value`/`php_admin_value` in a pool gives a warning and the pool starts as usual (these settings are decided by the FPM master). The diagnostic files are opened without following a symbolic link in the last part of the path (folders are not checked: put them somewhere only the FPM user can write) and without waiting (a FIFO with no reader does not block the start); an existing one is used only if it is a regular file of the same user with no permissions for group or others (a new one is created with mode 600); otherwise there is a warning and it is not written.

`instala/prueba.sh` repeats the checks inside a throwaway container: the refusals above, install, install again, real failures after the backup (a broken `.so`, a registry that cannot be written, the new build never answering, FPM going down), an interruption with SIGTERM halfway, two installers at once, several pools in one file, removal, and each time `/etc/php`, the extension directory and `/var/lib/opmelt` compared with how they were before (contents, permissions, owner and links). `pruebas/distro-nativa.sh` runs native functions with each distribution's own PHP and compares the output with that PHP without Opmelt, in the CLI and in FPM.

## Find the bottlenecks of any PHP site

New in 0.3.0. The detector watches a site while it is used and says where the time goes, what to look at first, and the most each thing could save. It knows nothing about any particular application. It is off by default.

1. Add one line to `opmelt.ini` and reload PHP-FPM. The folder must be writable only by root:

   ```
   opmelt.detecta=/var/lib/opmelt/detecta.tsv
   ```

2. Use the site as usual for a few minutes, then read the report:

   ```
   sudo php detector/informe.php /var/lib/opmelt/detecta.tsv --en
   ```

3. Remove the line and reload PHP-FPM.

The report separates CPU from waiting (database, cache server, other servers, session lock, `sleep`, files), and lists findings such as the same query repeated inside a loop, class files searched on disk, files that OPcache does not keep, a busy garbage collector, or one PHP function that takes too much. Each has a **ceiling**: what you would save if that work disappeared completely. Ceilings overlap, so they do not add up, and they are not a promise. `--ruta=text` looks only at some addresses, `--json` gives the same data for other tools, and `--es` is Spanish.

What it writes: function names, files, lines, times and counts. It does not write queries, arguments or values. Of each address it keeps the host, the path and the names of the parameters, not their values. In the path, numbers, e-mail addresses, long keys and whatever follows words such as `reset` or `token` become `#`; an ordinary name (`/users/alice`) stays. The file is readable only by its owner and stops growing at 64 MB (`opmelt.detecta_mb`). `opmelt.detecta_us` sets how often it looks, in microseconds of CPU (5000 by default).

**Cost while it is on:** about 2% more CPU (1.020 [1.017–1.022] over the extension alone, on the VPS: about 3% on Drupal and 0.7% on WordPress) and 1.5 MB more per worker. PHP's peak memory per page does not change. It is meant for a few minutes of measuring, not to stay on. The pages were identical with it on.

**From the report to native code.** If a loop of numbers takes much of the CPU, the report says so, and the Rust recompiler can convert only those functions:

```
php detector/informe.php detecta.tsv --candidatas > list.txt
bash recomp/genera.sh <recorded opcodes> hot.so --solo list.txt
```

To convert the loops of a whole program and let each one earn its place while it runs, use `--solo-bucles` instead of `--solo list.txt`.

`pruebas/detecta-nativo.sh program.php` does the whole path in the test container and checks that the output does not change. On a small program made for this test (`pruebas/calculo.php`), it picked 2 functions and the program went from 516 ms to 151 ms on the VPS, with the same output. Drupal and WordPress have no such loops, and the report says that too.

## Verification

Full conversion: 64,734 functions and 2.1 million opcodes, with no changes to Drupal or WordPress.

- PHP's own tests, repeated with 0.3.2: 14,535 pass and 8 do not, the same ones as with plain PHP, both with everything converted and with the loops always native. Among them, 168 turn on the JIT or the OPcache file cache; there Opmelt switches itself off and prints a warning, and that line was removed before comparing. With the tuned engine they were run in earlier versions.
- 25 public URLs, repeated with 0.3.2: same output as PHP. Values that change on every request, such as form tokens, are normalised before comparing.
- 32 admin pages: the only differences are random data.
- Creating, editing and deleting content works on both sites.

The full conversion of both sites, the admin pages and the editing were checked in earlier versions. With 0.3.2 the output was also the same as PHP's in the hand-written difficult cases, 426 random programs and 136,525 edge cases of arithmetic. Valgrind, on two of those cases and eight random programs, found no invalid access and no memory lost that PHP alone does not lose. This does not prove there are no faults left: 0.3.1 passed similar checks, except PHP's own tests, and still had faults.

## Performance

CPU time relative to stock PHP with OPcache and no JIT; lower is better. Each figure is the median over 16 server restarts. The control column is PHP measured against itself, so it shows the noise.

| Page | Tuned engine + 2 MB pages, two runs | Control, same runs |
|---|---|---|
| Drupal front page, no cache | 0.90 / 1.01 | 1.03 / 1.10 |
| Drupal login, no cache | 0.91 / 0.91 | 0.97 / 1.02 |
| WordPress front page | 0.96 / 0.93 | 0.99 / 0.96 |
| WordPress search | 0.94 / 0.95 | 0.96 / 1.00 |
| **Mean** | **0.93 / 0.95** | **0.99 / 1.02** |
| Mean [95% interval] | [0.91–0.94] / [0.92–0.97] | [0.96–1.03] / [1.01–1.07] |

Five other pages that were not used to tune the engine gave 0.93 [0.91–0.96], with a control of 1.00 [0.97–1.04]. In those runs total memory did not change (102 MB against 101 MB, PSS of master + four workers, after the measured requests). Measured later on the VPS, 2 MB pages added about 5.4 MB per server (see below).

Where it comes from:

- **Engine** (`docker/motor.sh`): the same PHP source, built with a profile of these sites (PGO) and link-time optimisation. On its own: 0.95 [0.90–0.98]. Position-independent or not: no difference detected (1.007 [0.992–1.027]).
- **2 MB pages** (extension, off by default since 0.2.5; `opmelt.paginas=2m` or `NATIVO_PAGINAS=2m` turns them on): OPcache's shared memory and PHP's own code move to huge pages, with no system configuration. On the laptop the saving was too close to the noise to be certain (0.97 [0.92–0.99]). On the Linux VPS (0.3.0) it was clear. With stock PHP-FPM, 2 MB pages alone gave 0.968 [0.965–0.971] on WordPress and 0.948 [0.944–0.952] on Drupal. Two later runs gave 0.981 and 0.965, and 0.958 and 0.957. The PHP peak per request did not change. The PSS of the master and four workers grew by 5–6 MB per server, and the cost does not grow with the number of workers or pools. Measured by parts, the saving comes from OPcache: `opmelt.paginas=opcache` alone gave 0.983 on WordPress and 0.970 on Drupal for half the memory (+2.9 MB), while PHP's code alone gave 0.996. Each separate FPM master pays its own 8 MB copy of the code, so with several masters on one machine use `opcache`. Start-up did not change in any way that matters; the first cold pass after a start is about 4% slower while OPcache moves to 2 MB pages. They stay off by default (see `FINDINGS.md`).
- **The extension on stock PHP-FPM, default settings** (no 2 MB pages, 0.2.5): in a campaign that rotated the variants between servers, the extension alone showed about 2% CPU overhead per request (1.019 [1.006–1.032]). With 68 native functions no net improvement over stock PHP was detected (0.996 [0.980–1.011]). The cause of the overhead is still open; memory placement is a hypothesis. No effect was detected from two switches that change what the extension sets up in each process. On a quieter Linux VPS (12 vCPU Haswell; overall CPU-per-request intervals of about ±0.3% in the main campaign) the extension alone showed no overhead on that server (0.997 [0.995–1.000]; no effect detected under load with 1-4 workers either), while the 68-function library cost 2-3% more CPU than the extension alone (up to 4% on WordPress): loading that library is not recommended. Stock PHP stays the reference. See `FINDINGS.md` and `vps/LEEME.md`.
- **Code for one application** (tried, not included): two WordPress functions rewritten by hand in Rust saved 5.1% on WordPress and nothing on Drupal. They were left out because Opmelt is meant for any PHP application. See `FINDINGS.md`.
- **Native code on pages**: adding the 66 hottest functions on top makes no detectable difference (0.995 [0.97–1.03]: anything from 3% less to 3% more). With 282 functions it used 7% more, and with everything native 14–27% more (measured with an older meter). With only the loops: 4.5% more in 0.3.0; since 0.3.1, where each loop has to earn it, 0.3–0.5% more (in 0.3.2, 0.4% [0.1–0.6%] after 5 warm-up visits and 0.5% [0.3–0.6%] after 60). The library for both sites takes 28 MB, and the server used 22 MB more memory (PSS).

Why native code does not help here, most likely: the bottleneck is memory, not computation (a hypothesis until hardware counters can be read). The interpreter takes 20–33% of the time and the rest is PHP's C runtime. Native code is many times larger than opcodes, so what it saves in instructions may be lost in instruction-cache misses (also unconfirmed without hardware counters). Inlining short functions was built and tested; it saved nothing on these pages and was removed.

### Programs with loops

Measured on the VPS with 0.3.2 (Haswell, one core, 15 alternating runs, `--solo-bucles`). Geometric mean of the ratios with its 95% interval; lower is better:

| | Against PHP | Against PHP's JIT |
|---|---|---|
| 16 programs, `pruebas/general/numeros.php` | 0.248 [0.246–0.250] | 0.518 [0.514–0.523] |
| `Zend/bench.php`, average of its 18 tests | 0.286 [0.284–0.288] | 0.798 [0.791–0.804] |
| `Zend/bench.php`, the whole program | 0.277 [0.274–0.280] | 0.761 [0.752–0.771] |
| `Zend/micro_bench.php`, average of its 35 tests | 0.265 [0.264–0.266] | 0.906 [0.901–0.909] |
| `Zend/micro_bench.php`, the whole program | 0.439 [0.435–0.445] | 0.943 [0.930–0.950] |
| 14 everyday programs, `pruebas/general/examen2.php` | 0.888 [0.880–0.893] | 1.201 [1.192–1.213] |

The last row is code nobody tuned for: those programs were kept unread until 0.3.1 was finished. It describes those 14 and is not a forecast for others. Five improve a lot (0.54 to 0.83) and one a little (0.978 [0.962–0.992]). Three are slower than PHP: `enrutador` 1.090 [1.040–1.114], `hoja` 1.070 [1.042–1.095] and `almacen` 1.023 [1.004–1.042]. The other five show no clear difference. In the other sets (69 tests), PHP's JIT was faster in 22, counting only those where the whole interval favours it; most of them read or change object properties. One was slower than PHP (creating objects, 1.033 [1.011–1.067]). Filling arrays and templates made of PHP's own functions gain little or nothing. More detail in [FINDINGS.md](FINDINGS.md). Each program is converted ahead of time; with `--solo-bucles` a loop runs in PHP for its first 2,000 passes or so. These are small programs that compute; a page that waits for a database gains nothing from this. Run the detector first.

**Unrelated to Opmelt but worth doing on any Drupal site:** generate an optimised Composer class map (`composer dump-autoload --optimize`, or `"optimize-autoloader": true` in `composer.json`). On the test site, stock PHP then used about 6% less CPU on uncached pages (on a Linux VPS: 0.942 [0.939–0.945]; on the login page 10% less). Since 0.2.6 the test site is built that way. See `FINDINGS.md`.

All the measurements, including what did not work, are in [FINDINGS.md](FINDINGS.md). What could still be improved, with an estimate for each item, is in [ROADMAP.md](ROADMAP.md).

To use the tuned setup on ports 8602 and 8604 (building the engine took 12 minutes here):

```
docker compose exec taller bash -c "PIE=1 LTO=1 bash /trabajo/docker/motor.sh rapido"
docker compose exec -e MOTOR=rapido taller bash /trabajo/docker/sirve.sh nativo
```

The runs in the table also had 2 MB pages; add `-e NATIVO_PAGINAS=2m` to the second command to repeat them that way.

## Limitations

- PHP 8.5 only, NTS, x86-64, and a PHP built with Zend's hybrid VM (the default when PHP is built with gcc); the extension's build stops otherwise. The native library is built with gcc. The extension builds against the PHP that is installed; a native library only loads on the exact PHP version it was generated for (8.5.13 here).
- Not compatible with the OPcache JIT, the OPcache file cache or observer extensions. It disables itself if it finds them.
- With 2 MB pages turned on, OPcache is restricted to 2 MB-aligned addresses: about 220 random positions with the 512 MB OPcache configured here (415 with the default 128 MB), chosen once per server start and shared by its workers, instead of the kernel's usual range. Build the engine with `PIE=1` (as above) so PHP's own code keeps full address randomisation (ASLR); it measured the same speed.
- 2 MB pages for OPcache need Linux 6.1 or later (only when turned on). Without it, everything keeps working with 4 KB pages.
- Not tested with contributed modules, plugins, file uploads or real sites. Concurrent load was tested on one laptop and on one Linux VPS (specific pages, warm caches, 1-4 workers; the order of variants was only partly balanced).
- Code comments and script names are in Spanish.
- The `_*.php` helper pages are for local testing and must never be on a public site.

## Credits

Opmelt is created, directed and maintained by [NeloEH](https://github.com/NeloEH), who supervised and reviewed the work.

## License

MIT. Some parts derive from the Zend Engine and keep its license; see [NOTICE](NOTICE).
