# Opmelt

Experimental static recompiler for PHP 8.5. It turns the opcodes of an existing, unmodified application into native machine code ahead of time. Drupal 11.5 and WordPress 7.2 run on it and render the same pages.

**It is not faster than PHP on real pages yet.** See [Performance](#performance). Do not use it in production.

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

- PHP's own tests: the same 14,535 pass with and without native code.
- 25 public URLs: same output as PHP. Values that change on every request, such as form tokens, are normalised before comparing.
- 32 admin pages: the only differences are random data.
- Creating, editing and deleting content works on both sites.

## Performance

CPU time relative to PHP with OPcache and no JIT; lower is better. PHP measured against itself varied by up to 9%.

| Page | Everything native | 283 hottest functions |
|---|---|---|
| Drupal front page, no cache | 1.16 | 1.05 |
| Drupal login, no cache | 1.27 | 1.02 |
| WordPress front page | 1.14 | 1.08 |
| WordPress search | 1.19 | 1.01 |

A second run of the 283-function build gave 1.03 to 1.14. Micro-benchmarks range from 0.46 (integer loop) to 1.25 (method calls).

Why: in the WordPress search page only about 27% of the CPU instructions belong to the interpreter. The rest is PHP's C runtime, which does not change. Functions are short, so entering and leaving them costs almost as much as is saved. Inlining and type inference are the next steps.

## Limitations

- Tied to the exact PHP build: 8.5.13, NTS, x86-64, gcc, hybrid VM.
- Not compatible with the OPcache JIT, the OPcache file cache or observer extensions. It disables itself if it finds them.
- Not tested with contributed modules, plugins, file uploads, concurrent load or real sites.
- Code comments and script names are in Spanish.
- The `_*.php` helper pages are for local testing and must never be on a public site.

## Credits

Opmelt is created, directed and maintained by [NeloEH](https://github.com/NeloEH), who supervised and reviewed the work, with the help of AI.

## License

MIT. Some parts derive from the Zend Engine and keep its license; see [NOTICE](NOTICE).
