# Findings

What was measured while looking for speed in Opmelt 0.2.0, including what did not work. Drupal 11.5 and WordPress 7.2, PHP 8.5.13 NTS, OPcache on, JIT off, one laptop (i5-12450H, WSL 2, Linux 6.6). Ratios are CPU time relative to stock PHP; lower is better. Brackets are 95% intervals.

## Results

| Setup | Ratio | PHP against itself, same run |
|---|---|---|
| Tuned engine + 2 MB pages, first run | 0.932 [0.912–0.944] | 0.991 [0.964–1.027] |
| Same, second run | 0.949 [0.922–0.971] | 1.023 [1.006–1.069] |
| Same, five pages not used for tuning | 0.934 [0.907–0.964] | 1.001 [0.971–1.035] |
| Tuned engine only | 0.946 [0.902–0.977] | not in this run |
| 2 MB pages only | 0.970 [0.915–0.988] | not in this run |

| Native code | Compared with | Ratio |
|---|---|---|
| 66 hottest functions | tuned engine + 2 MB pages | 0.995 [0.973–1.025] |
| 282 functions | tuned engine + 2 MB pages | 1.072 [1.061–1.083] (earlier version of the meter) |

## Memory is the bottleneck, not computation

- An opcode takes about 7 ns in the WordPress search page and 20 ns in the Drupal login page. In a simple loop it takes less than 2 ns.
- The interpreter takes 20–33% of the time. PHP's C runtime takes about 65%.
- Calling and returning from functions takes about 17.5% of the time. Type checks take about 3.5%.
- Fewer instructions did not mean less time. Inlining the support routines into 282 native functions removed 7% of the instructions on the WordPress search page, but the hot code grew 2.7 times and the estimated cycles stayed the same (1.001).

Simulated cycles (callgrind, relative to stock PHP), which repeat to within 0.1%:

| Build | Drupal login | WordPress search |
|---|---|---|
| Profile-guided engine | 0.952 | 0.974 |
| + no position-independent code | 0.934 | 0.962 |
| + link-time optimisation | 0.928 | 0.957 |
| Stock engine + 954 native functions | 1.061 | 1.085 |
| Stock engine + 282 native functions | 1.022 | 1.058 |

The simulator does not model 2 MB pages.

## What did not work

- **Inlining short functions.** A second, frameless version of short functions that only read and compute. It passed all the result tests, but only about 10% of the calls qualify and it saved nothing (1.065 with it, 1.058 without it, simulated WordPress search). Removed.
- **Type inference.** Not built. The avoidable checks are about 1% of the time, less than the noise.
- **BOLT.** LLVM 16's instrumented PHP binary crashed on start. Not pursued.
- **`opcache.huge_code_pages` and `USE_ZEND_ALLOC_HUGE_PAGES`.** No measurable difference on this kernel.

## 2 MB pages without system configuration

`MADV_COLLAPSE` (Linux 6.1) turns OPcache's shared memory into huge pages even when the system has them disabled for shared memory. Two details matter:

- It fails unless the mapping starts on a 2 MB boundary. OPcache picks its own address, so the extension reserves the surrounding range during startup and leaves one aligned gap.
- Empty blocks cannot be collapsed, so blocks are converted as they fill up.

## Measuring

- Speed changes each time PHP restarts, because the process lands in different memory. Repeating requests does not average that out; restarting does.
- Always include PHP measured against itself. On a single page it varied by up to 10%.
- Drupal keeps working after the response is sent (`fastcgi_finish_request`). CPU read when the response arrives misses that work.
- A core that sleeps between requests adds noise. `pruebas/repite.py` keeps it awake with an idle-priority loop.
- When training the engine, the FPM worker exits without writing its profile. It has to be asked to (`__gcov_dump`), and `sum_max` must not be zero.
