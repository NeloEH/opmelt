# Roadmap

What could still make Drupal and WordPress pages use less CPU, after 0.2.5. Each item has a ceiling (the share of the work it touches, from profiles and simulation) and a probable gain in measured time. The two are different: in 0.2.x, cutting instructions often saved no time, because the pages wait on memory, not on computation. Gains do not add up. Nothing is kept unless it beats the noise of `pruebas/repite.py` (about ±3%) with results identical to PHP.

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
| 8 | Native code only for hot regions | 21–33%, loose | 0–2% | 66 whole functions gave 0.995; regions not tried. |
| 9 | Memory allocator locality | 4–6% | 0–0.7% | Not started. |

## Not planned

- **Converting everything to native code.** 282 functions used 7% more CPU: the code grows and instruction-cache misses eat the savings.
- **Sharing immutable arrays between requests.** It would skip building values, but results stop matching PHP: a value containing `NAN` would compare equal to itself, and `memory_get_usage()` and `memory_limit` would change.
- **BOLT.** With sampling it works only in its weakest mode, and measured 1.014: nothing on top of PGO.
- **PHP's JIT.** Measured: 1.024–1.065 against plain PHP on these pages, worse than the tuned engine alone.
- **Type inference for native code.** Built and measured: identical results, 1.012 on pages. Removed; see FINDINGS.md.
- **A general rewrite in Rust.** Rust brings safety and good tooling, not speed by itself. The time is spent in PHP's own data structures (hash tables, reference counting, allocation), which any code has to use to produce identical results. Native code does win in tight loops (0.46 on an integer loop), but these pages are not tight loops.

## Next step

Item 2 or 3. Both need a profile first that weights coverage by bytes and by calls, and a measurement of how much is left once the work is spread across many requests in each worker.
