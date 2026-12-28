# Roadmap

What could still make PHP pages use less CPU, after 0.3.2. Only general work is planned: things that help any PHP application, not code written for WordPress or Drupal. Those two are the test sites. Each item has a ceiling (the share of the work it touches, from profiles and simulation) and a probable gain in measured time. The two are different: in 0.2.x, cutting instructions often saved no time, because the pages wait on memory, not on computation. Gains do not add up. Nothing is kept unless it beats the noise of `pruebas/repite.py` (about ±3%) with results identical to PHP.

## Where the time goes

Drupal login page, tuned engine, one request (callgrind): 64.6 M instructions.

- `unserialize()` and what it calls: 28.5%. Parsing about half of that; the rest is building arrays, strings and objects.
- The interpreter: 20–33% of measured time (perf). PHP's C runtime: most of the rest.
- Hash table lookups: 6–8%. Interned string lookups: 3–7%.
- Compiling files again (`lex_scan`, `zendparse`): 1.3%.

## Items

| # | Item | Ceiling | Probable | Status |
|---|---|---:|---:|---|
| 1 | `unserialize()` templates, arrays and `stdClass` | 28.5% of instructions | 0–1% | Tried in 0.2.5: −6% instructions, no change in time. Removed. |
| 2 | Templates for objects of other classes and back-references | 12.5% of instructions | 1–3% | Not started. Needs class lookup, declared and typed properties, `__wakeup()` and `__unserialize()` in PHP's exact order. |
| 3 | Interned string lookups outside `unserialize()` | 6% | 1–3% | Not started. Must follow OPcache's rules for shared memory. |
| 4 | A faster general `unserialize()` parser | 14% | 1–4% | Not started. Better done in PHP itself than in an extension. |
| 5 | Avoid compiling the same files again | 1.3% | 0–1% | Not started. |
| 6 | Per-site caches for array lookups | 11% × coverage | 0–1% | Not started. |
| 7 | Remember class relationships (`instanceof`) | 1.2% × coverage | 0.1–0.4% | Not started. |
| 8 | Native code only for hot regions | 21–33%, loose | none | 66 whole functions gave 0.995. In 0.3.0, only the loops and calculations of both sites (793 functions): 4.5% more CPU. Closed as a way to speed up pages; it pays off in programs with loops of their own. Since 0.3.1 loops start in PHP and earn native code: 0.3–0.5% more CPU on pages instead of 4.5%, and 11–12% less time than PHP on average in 14 everyday programs, five of which give nearly all of it. |
| 9 | Memory allocator locality | 4–6% | 0–0.7% | Not started. |

## How far it can go (24 December)

CPU saved on the pages measured here, against stock PHP with the same settings and Composer's optimised class map, on the Linux VPS:

| | WordPress | Drupal |
|---|---:|---:|
| The extension alone, default settings | 0% | 0% |
| The extension with 2 MB pages, stock PHP-FPM (three runs) | 2–4% | 4–5% |
| Tuned engine alone (PGO and LTO) | 4.7% | 6.1% |

The tuned engine and 2 MB pages have not been measured together on the VPS without other changes, so no total is given. A persistent object cache (APCu or Redis) would save far more, but it changes what runs, so it is outside "identical results".

## Not planned

- **Converting everything to native code.** 282 functions used 7% more CPU: the code grows and instruction-cache misses eat the savings.
- **Sharing immutable arrays between requests.** It would skip building values, but results stop matching PHP: a value containing `NAN` would compare equal to itself, and `memory_get_usage()` and `memory_limit` would change.
- **BOLT.** With sampling it works only in its weakest mode, and measured 1.014: nothing on top of PGO.
- **PHP's JIT.** Measured: 1.024–1.065 against plain PHP on these pages, worse than the tuned engine alone.
- **Type inference for whole sites.** Built and measured in 0.2.x: identical results, 1.012 on pages. Removed. The version of 0.3.0, which keeps numbers in registers, is for programs with loops; see FINDINGS.md.
- **A general rewrite in Rust.** Rust brings safety and good tooling, not speed by itself. The time is spent in PHP's own data structures (hash tables, reference counting, allocation), which any code has to use to produce identical results. Native code does win in loops (see README.md), but these pages are not loops. A narrow rewrite of functions that scan a lot of text can pay, but only for the application it is written for.
- **Code for one application.** Two WordPress functions rewritten in Rust saved 5.1% there and nothing elsewhere. They are not included; see FINDINGS.md.

## Next step

The detector answers where the time goes in any PHP application. On the two test sites it says the same as the older, finer measurements: no loop is worth converting, and the time is spread over the application's own PHP code, PHP's own functions and the database.

1. Run it on PHP applications of other kinds, to learn which bottlenecks repeat. Only what repeats is worth building into Opmelt.
2. Take what repeats to native code in a general form, inside PHP's own functions (items 2–4 and 9), never by copying code from an application.
3. In loops: methods that change the properties of their own object, building arrays (`$a[] = …`) and creating objects, which today gain little or nothing. For properties, check the object once per loop instead of on every access, which is where PHP's JIT wins.
4. Let a loop that went back to PHP be judged again later. Today the verdict stands until the server restarts.
5. Make the native library smaller. It is almost all of the extra memory (22 MB per server on the test sites).
6. Measure the tuned engine and 2 MB pages together on the VPS.
