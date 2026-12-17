# Opmelt

Experimental static recompiler for PHP 8.5. It turns the opcodes of an existing, unmodified application into native machine code ahead of time. Drupal 11.5 and WordPress 7.2 run on it and render the same pages.

**The tuned setup uses about 5–7% less CPU than stock PHP on real pages. That gain comes from a tuned PHP engine and 2 MB memory pages, not from the native code, which is at best as fast as the interpreter there.** See [Performance](#performance). Do not use it in production.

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

## Verification

Full conversion: 64,734 functions and 2.1 million opcodes, with no changes to Drupal or WordPress.

- PHP's own tests (about 14,535 passing): no new failures with native code, with the tuned engine, or with both.
- 25 public URLs: same output as PHP. Values that change on every request, such as form tokens, are normalised before comparing.
- 32 admin pages: the only differences are random data.
- Creating, editing and deleting content works on both sites.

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

Five other pages that were not used to tune the engine gave 0.93 [0.91–0.96], with a control of 1.00 [0.97–1.04]. Total memory did not change (102 MB against 101 MB for five processes).

Where it comes from:

- **Engine** (`docker/motor.sh`): the same PHP source, built with a profile of these sites (PGO), link-time optimisation and no position-independent code. On its own: 0.95 [0.90–0.98].
- **2 MB pages** (extension): OPcache's shared memory and PHP's own code move to huge pages, with no system configuration. On its own: 0.97 [0.92–0.99], too close to the noise to be certain.
- **Native code**: adding the 66 hottest functions on top changes nothing (0.995 [0.97–1.03]). With 282 functions it used 7% more, and with everything native 14–27% more.

Why native code does not help here: the bottleneck is memory, not computation. The interpreter takes 20–33% of the time and the rest is PHP's C runtime. Native code is many times larger than opcodes, so what it saves in instructions is lost in instruction-cache misses. Inlining short functions was built and tested; it saved nothing on these pages and was removed. In tight loops native code does win: 0.46 on an integer loop.

All the measurements, including what did not work, are in [FINDINGS.md](FINDINGS.md).

To use the tuned setup on ports 8602 and 8604 (building the engine took 12 minutes here):

```
docker compose exec taller bash -c "LTO=1 bash /trabajo/docker/motor.sh rapido"
docker compose exec -e MOTOR=rapido taller bash /trabajo/docker/sirve.sh nativo
```

## Limitations

- Tied to the exact PHP build: 8.5.13, NTS, x86-64, gcc, hybrid VM.
- Not compatible with the OPcache JIT, the OPcache file cache or observer extensions. It disables itself if it finds them.
- The tuned engine is not position-independent and OPcache gets a fixed address, which weakens address randomisation (ASLR). `PIE=1` builds a relocatable engine.
- 2 MB pages for OPcache need Linux 6.1 or later. Without it, everything keeps working with 4 KB pages.
- Not tested with contributed modules, plugins, file uploads, concurrent load or real sites.
- Code comments and script names are in Spanish.
- The `_*.php` helper pages are for local testing and must never be on a public site.

## Credits

Opmelt is created, directed and maintained by [NeloEH](https://github.com/NeloEH), who supervised and reviewed the work, with the help of AI.

## License

MIT. Some parts derive from the Zend Engine and keep its license; see [NOTICE](NOTICE).
