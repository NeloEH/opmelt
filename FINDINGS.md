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

«0.995 [0.973–1.025]» and the later 1.015 [0.977–1.048] mean no improvement was detected: they are compatible with about 2% less CPU or 5% more, not with an exact zero. The older losses of 14–27% with everything native were measured with `bench.py`, which reads the CPU as soon as the response arrives and misses the work Drupal does after it; they need repeating with `repite.py` before carrying the same weight.

## Memory is probably the bottleneck, not computation

This is a hypothesis with evidence for it, not a proven cause: hardware counters (cache and TLB misses) are not available under WSL 2, the cycle estimates below come from a simulator formula, and a profiler sample only says where the time is spent, not whether a translator could avoid the calls that cause it.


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
- **Type inference.** Built and measured after 0.2.0 (see below): correct, but no gain on pages. Removed.
- **BOLT.** Tried again after 0.2.0 with sampling instead of instrumentation (see below): no gain. Removed.
- **`opcache.huge_code_pages` and `USE_ZEND_ALLOC_HUGE_PAGES`.** No measurable difference on this kernel.
- **Rebuilding `unserialize()` results from templates.** See below. Removed.

## `unserialize()` in Drupal (after 0.2.0)

Without a cache server, Drupal reads its caches from the database and unserializes them on every request: the service container, configuration, plugin discovery. On the login page (callgrind, tuned engine) `unserialize()` and everything it calls is 28.5% of the instructions: 425 calls and 1.5 MB per request, the same strings every time. Loading classes and creating objects are small; most of it is parsing and building arrays and strings.

The experiment, per worker process: the second time a string arrives, its result is recorded as a template (only arrays, scalars and `stdClass`, and only if serializing the result gives back exactly the input). From the third time on, the result is rebuilt from the template with the same Zend calls and in the same order as PHP's parser. Nothing is shared between requests. Strings with other classes or back-references still go through PHP.

- Results identical to PHP: values, warnings, `memory_get_usage()` after each call, object ids, garbage collector roots, `NAN`, nested calls inside `serialize()`, with and without OPcache. The 25 pages were identical too.
- The code review found real problems in the first version, all fixed before measuring again: a nested `serialize()` context could be corrupted, the validation step changed the garbage collector, and reusing OPcache's interned string pointers was only safe while the worker is registered with OPcache.
- Simulated: 6% fewer instructions on the login page (60.8 M against 64.6 M), but only 1% fewer estimated cycles, because reading the template and the stored copy of the input adds cache misses. WordPress barely uses it (0.4%).
- Measured: 0.994 [0.975–1.006] and 0.994 [0.977–1.022] against the same setup without it. Not above the noise, so it was removed. The cost that remains is building the values (allocation, hash inserts, interned string lookups), which an exact rebuild cannot skip, and the 31% of the bytes with other classes.

What could go further is in [ROADMAP.md](ROADMAP.md).

## PHP's JIT compared with Opmelt (after 0.2.0)

Same machine, 16 restarts per run, 95% interval. Below 1 means less CPU. «Tuned engine» is the PGO + LTO build with 2 MB pages from 0.2.0, without native code.

| Comparison | Pages | Result |
|---|---|---|
| PHP + JIT (tracing) / PHP | the four measured pages | 1.024 [1.012–1.044] (Drupal home 1.147) |
| PHP + JIT (tracing) / PHP | five pages not used for tuning | 1.065 [1.022–1.084] |
| PHP + JIT (function) / PHP | the four measured pages | 1.045 [1.030–1.082] |
| tuned engine / PHP | the four measured pages | 0.896 – 0.927 |
| tuned engine / PHP + JIT | five pages not used for tuning | 0.874 [0.836–0.895] |
| tuned engine + JIT / tuned engine | the four measured pages | 1.051 [1.031–1.067] |
| tuned engine + native code / tuned engine | the four measured pages | 1.015 [0.977–1.048] |
| tuned engine + native code / tuned engine + JIT | five pages not used for tuning | 0.955 [0.949–0.972] |

- On these pages the JIT costs CPU instead of saving it: most of the time goes to the engine's own C code (hash tables, strings, memory), not to PHP operations the JIT could compile.
- Native code beats the JIT on pages, but only because the JIT makes them slower. Against the same tuned engine without JIT it is within the noise. The best setup measured is still the tuned engine alone.
- Not done: hardware counters (cycles, cache misses, TLB misses, branch misses). `perf stat` reports them all as «not supported» under WSL 2; it needs native Linux.
- On pure computation (`pruebas/cpu.php`) the JIT is much faster than native code on calls, objects and lists (0.28–0.60 against 1.0–1.2); native code only wins on a plain integer loop (0.47 against 0.76).

### Several users at once

`pruebas/carga.py`: plain PHP and the tuned engine (4 workers each, on the same 4 cores, taking turns), a random mix of the four pages for 20 seconds, 6 rounds with restarts, medians. Three separate runs; noisier than `repite.py`, so ranges are given.

| Users | Requests per second | p95 response time | CPU per request |
|---|---|---|---|
| 1 | +0 to +6% | −2% to +6% | −1% to −7% |
| 4 | +2% to +21% | +1% to −18% | −4% to −19% |
| 8 | +14% to +18% | −13% to −22% | −13% to −17% |

The lowest figures at 4 users are from the run with the PIE engine (C2). These runs compare plain PHP with the tuned engine, without native code, and `carga.py` does not clear Drupal's caches during the load; they back the tuned engine under load, not the translator. The saving holds under load and grows with 8 users, when workers compete for the processor caches. One laptop, two cores with hyperthreading: needs repeating on other hardware.

Not done yet: native Linux on other hardware (waiting for the machine), and Symfony and Laravel (postponed by the owner).

### Address randomisation (ASLR)

- OPcache's shared memory had a fixed address, because the extension leaves one 2 MB-aligned gap for it. The gap is now placed at random on each start (about 220 positions with the 512 MB OPcache used here, 415 with 128 MB, in the 1–2 GB range where OPcache maps it; chosen once per server start and inherited by the workers; without the extension the kernel varies it by up to 32 MB). 2 MB pages still work and pages are identical.
- The tuned engine was built without position-independent code. Built with `PIE=1` (same PGO and LTO), its code lands at a random address and the 2 MB code pages still work. Against the engine without PIE: 1.007 [0.992–1.027]. No measurable cost, so `PIE=1` is now the recommended build.

### BOLT

LLVM 16, profile from `perf record -e cpu-clock` (no branch records under WSL 2) over 30 rounds of the 25 pages, on the tuned engine built with `--emit-relocs`.

- The extension maps PHP's code to 2 MB pages, which hides it from `perf` (96% of samples showed as anonymous memory). The profile is taken with `NATIVO_PAGINAS=4k`.
- GCC's hot/cold function splitting breaks BOLT 16 even with no optimization; the engine has to be built with `-fno-reorder-blocks-and-partition`. That alone costs nothing: 1.003 [0.973–1.037].
- In relocation mode (reordering functions) the binary crashes on start in `main` with any profile applied. Only `-relocs=0` works: blocks reordered inside 524 hot functions, pages identical.
- Measured against the tuned engine: 1.014 [0.981–1.032]. PGO already laid out the hot code; BOLT adds nothing measurable. Removed.

### Smaller native code, cheaper calls, superinstructions

Counted with exact per-function counters (`--cuenta`, one worker, see below), the 68 functions converted for the pages run 31.2% of the PHP instructions executed and 36.3% of the real PHP calls, and the pages do not get faster: 0.997 [0.959–1.018] against the tuned engine (table below). No gain is detected; the interval still allows anything from 4% less to 2% more. It does not show that cheaper calls or combined operations are useless: native code still builds frames, copies arguments, initialises and frees variables, and some lookups are repeated (when `dim()` in `rt.c` misses a key, Zend searches it again). Superinstructions were not tried; the call boundary is timed below.

- Same 68 functions compiled for size (`-Os`) instead of speed: 1.033 [1.006–1.050] against the tuned engine, worse than with `-O3`. Removed.
- With the 194 functions a different threshold picks, `-Os` gave 1.063: converting more code still costs more.
- Not done: escape analysis (not creating temporary arrays or objects nobody uses). Skipping them changes what PHP reports and compares: `memory_get_usage()`, object ids, destructor and garbage collector order, so results would stop matching PHP. It would also need to know the types and classes involved.

### Exact counters

After an external review of the code, the counters were redone. A library built with `--cuenta` now keeps eight counters per function: real PHP calls, re-entries after returning to the interpreter, instructions run, instructions handed to Zend, function ends, returns to the interpreter to call another function, and other returns. The support routines count their own hand-offs to Zend. They are read with one worker (`perfila.py` refuses more), outside the speed runs, and `cuenta-informe.py` stops with an error if, for any function, entries differ from exits (a `zend_bailout` or a fatal error leaves a function without its exit, so a profile has to finish cleanly). `repite.py` checks on every restart that the server started, that the library loaded is the one requested (path, date and size) with functions linked, or that there is none. It does not prove that those functions ran during the timed requests; that is measured separately, with `--cuenta`.

| 68 functions chosen by | Share of PHP instructions | Share of real calls | Done in C | Handed to Zend | Returns to the interpreter per call | Against the tuned engine |
|---|---|---|---|---|---|---|
| repetition (instructions / size), as before | 31.2% | 36.3% | 77.9% | 22.1% | 0.61 | 0.997 [0.959–1.018] |
| work done in C (instructions − 2 × handed to Zend − 10 × re-entries) | 26.5% | 26.3% | 82.6% | 17.4% | 0.49 | 1.001 [0.988–1.032] |

- The older «38% of the calls» included re-entries; real calls are 36.3%.
- What is handed to Zend is concentrated in a few operations: on the WordPress home page, writes into arrays (all of them), global variables (all), 25% of array reads (keys that are missing, searched again by Zend) and 27% of property writes. `strlen` is 0.5% of the instructions, so merging a property read with `strlen` was not worth building.
- Choosing functions by the work they do in C improves every counter but not the time. Removed; the patch is kept outside the repository.

### Official PHP-FPM with only `zend_extension` (after 0.2.0)

The goal is an extension loaded into stock PHP-FPM, without rebuilding PHP. Same meter (16 restarts); base is stock PHP-FPM, «extension» adds `zend_extension=nativo.so` with no library (2 MB pages only), «+ 68 functions» adds the native library.

| Setup | First run | Second run |
|---|---|---|
| Extension alone / stock PHP | 0.961 [0.935–0.989] | 0.967 [0.956–0.986] |
| Extension + 68 functions / stock PHP | 0.975 [0.957–0.990] | 0.974 [0.948–0.989] |
| 68 functions / extension alone | 1.002 [0.975–1.027] | 1.003 [0.980–1.015] |

In those two runs the extension used 3–4% less CPU than stock PHP, from the 2 MB pages and not from native code. Splitting the pages into their two parts later (below) did not confirm a stable saving, so they are now off by default.

### The call boundary

Before building a way to run interpreted functions without leaving native code, the boundary was timed: `g()` native calling `f()` 20 million times on one pinned core (median of 7 runs, libraries built like the page libraries).

| Call | ns per call |
|---|---|
| All interpreted (stock PHP) | 11.2 |
| Native → interpreted (leaves to the interpreter and comes back) | 10.1 |
| Native → native (direct call) | 10.3 |

Leaving and re-entering already costs about the same as a direct native call, and both are cheaper than the interpreter. Built with the plain `genera.sh` (support routines not inlined) the same calls took 13.5 and 16.3 ns: the old loss in call-heavy tests came from that build. Running interpreted functions from native code was not built.

### `ASSIGN_DIM` in C

`$a[key] = value` was always handed to Zend. It now runs in C when the array is a variable not shared with anything else, the key already exists, the element is not a reference, and dropping the old value cannot run PHP code or need the garbage collector; the new value is written before the old one is released, as Zend does. Everything else (inserting, separating, references, destructors, warnings) stays in Zend.

| Small test, per loop | Interpreter | Native, handed to Zend | Native, in C |
|---|---|---|---|
| 3 assignments that qualify | 25.1 ns | 24.0 ns | 15.5 ns |
| 2 that qualify, 3 that go to Zend | 78.2 ns | 87.5 ns | 72.0 ns |

Medians of 9 runs in random order, same generated C with and without the new lines, same results in every variant. `pruebas/adim.php` (references, shared arrays, destructors, undefined values, self-assignment, overflow, numeric string keys) gives the same output as PHP. Retained memory does not grow over 10, 2,000 and 8,000 rounds and is the same with and without the new path (loading any library adds a fixed 96 bytes), and valgrind reports no errors. A targeted case where one string is the array key, the old value and the temporary key was checked to run in C.

On the WordPress home page with the 68 functions, assignments handed to Zend went from 100% to 64% of 42,152: about 15,000 now run in C, roughly 0.04 ms of a 90 ms page. Too small to show in page measurements, so it was not measured there. Only 4 of the 22 assignment sites qualify; the rest append (`$a[] = v`) or write into a property (`$this->p[k] = v`).

### Type inference

The extension ran PHP's own type inference (the one the JIT uses) on every function, stored the types in the dump, and included them in the fingerprint; the generator then skipped type checks and overflow checks where PHP proved the operands are integers.

- Results identical to PHP: the official PHP tests with everything converted (14,535 passed, the same 4 network failures as plain PHP), the 25 pages, the write and side-effect tests, and a new test of edge cases (overflow to float, references, globals, mixed types) in `pruebas/tipos.php`.
- `cpu.php`, median of 5: integer loop 0.45 with types against 0.47 without; calls 1.04 against 1.20; the rest within noise. Still far from the JIT except on the integer loop.
- Pages: only 2 of the 1,566 converted operations had provable integer types. Tuned engine + native code with types / tuned engine: 1.012 [0.986–1.037].
- Not done: collecting observed types from real requests (a type profile). Only static inference was tried. With 2 provable operations out of 1,566 and a ceiling near 1%, it does not look worth it.
- «2 of 1,566» only counts operations PHP proved to be integers. It says nothing about classes, arrays, strings or types observed at run time, and is not a general ceiling for specialisation.
- The page test compared native code with types against the engine without native code, not the same library with and without types.
- Removed: it does not pass the threshold. The remaining cost of the integer loop is writing every value back to memory, which needs keeping values in registers (escape analysis), not just knowing their types.

## 2 MB pages without system configuration

### Split into their two parts (0.2.5)

Two switches separate PHP's code (`NATIVO_TEXTO=2m`) from OPcache's memory (`NATIVO_OPCACHE=2m`, or `alineada` to reserve the aligned gap without converting). Each run checked `/proc/<pid>/smaps` outside the timed part: every variant had huge pages exactly where expected. Same meter (12 restarts × 8 rounds), no native library, stock PHP as the shared reference; ratios are variant / variant.

| Comparison | Ratio |
|---|---|
| Code in 2 MB / all 4 KB | 0.993 [0.963–1.014] |
| OPcache in 2 MB / all 4 KB | 0.997 [0.975–1.013] |
| Both / code only | 0.956 [0.941–0.990] |
| Both / OPcache only | 0.996 [0.981–1.005] |
| Aligned gap only / all 4 KB | 0.985 [0.956–1.015] |

One comparison out of five showed a saving (about 4%); the other four were compatible with none. These runs do not measure the combined benefit with stability, nor attribute it to the page size alone. Memory (PSS of master + four workers, against stock PHP in the same run): code in 2 MB +5.7 MB, OPcache in 2 MB +3.0 MB, both +8.4 to +9.4 MB; all 4 KB +0.5 MB. Startup was not measured reliably in this round (the process that starts the modules and then leaves was missed; `pruebas/arranque.py` now counts it). They are kept as options and are off by default.

### Notes

`MADV_COLLAPSE` (Linux 6.1) turns OPcache's shared memory into huge pages even when the system has them disabled for shared memory. Two details matter:

- It fails unless the mapping starts on a 2 MB boundary. OPcache picks its own address, so the extension reserves the surrounding range during startup and leaves one aligned gap.
- Empty blocks cannot be collapsed, so blocks are converted as they fill up.

## Interned keys in `unserialize()` (0.2.5)

In the profile, `unserialize()` looking up array and object keys among OPcache's interned strings took about 4% of the Drupal login. Counted with `NATIVO_CUENTA_INTERNADO=1` (steady state, per request): 30,000–41,000 lookups on Drupal pages, 92% found, keys mostly 5–16 bytes; about 1,200 on WordPress. A small cache (1,024 slots, emptied on every request) would have hit 84% of them.

It was built, gave the same output as PHP (unserialize test with colliding keys, the 25 URLs, admin pages, valgrind), and was removed: timed with the same clock as OPcache's own lookup, looking in the cache costs about as much as what it saves (net −1.0 to −0.1 million TSC units per request; an exploratory correction for the clock's own cost gives about +0.5 million, around 0.1–0.2% of a Drupal page, but `rdtsc` is not precise enough for such short operations, so this is not an established saving). OPcache's lookup is already cheap. The decision rests on the page runs: two campaigns swapping the servers' roles, combined, gave cache on / off 1.008 [0.993–1.025], no improvement detected, with about 2% bias from the server's position (assumed the same in both campaigns). The patch is kept outside the repository; the counter stays, off by default.

## The extension on stock PHP-FPM with default settings (0.2.5)

Same meter (16 restarts × 8 rounds), 2 MB pages off, stock PHP-FPM as base:

| Setup | Ratio |
|---|---|
| Extension alone / stock PHP | 1.013 [1.003–1.031] |
| Extension + 68 functions / stock PHP | 1.007 [0.978–1.017] |
| 68 functions / extension alone | 0.985 [0.970–1.021] |

That campaign did not separate the variant from the server it ran on, so it was repeated with rotation (`pruebas/rota.py`, decision rule fixed in its header before measuring). Stock PHP on all three servers first (9 restarts × 8 rounds): control/base 1.001 [0.975–1.027], nativo/base 1.031 [0.999–1.063]. Then the three variants rotated between the three servers in a Latin square (18 restarts, 6 per rotation; intervals resample restarts within each rotation):

| CPU per request | Ratio |
|---|---|
| Extension alone / stock PHP | 1.019 [1.006–1.032] |
| Extension + 68 functions / stock PHP | 0.996 [0.980–1.011] |
| 68 functions / extension alone | 0.983 [0.967–0.999] |

With stock PHP-FPM, JIT off and huge pages off, the extension alone showed a CPU-per-request overhead close to 2% in this campaign. With 68 native functions no net improvement over stock PHP was detected. The simulations available do not identify a reproducible increase in instructions that would explain the overhead: in the simulator (callgrind, WordPress search) with a copy of PHP that has the same code plus symbols, the extension changed the instruction count by −0.04% and the simulated cache misses not at all, and `nativo.so` itself runs about 15 instructions per request; the official binary had shown +1.0%, but WordPress varied by about 3 million instructions between passes of the same code. One possible cause is the change in memory placement when the extension is loaded; it still has to be checked with hardware counters and controlled experiments. Memory with default settings: 97.4 MB against 97.5 MB for stock PHP (PSS, master + four workers, one restart).

Two switches tested whether something the extension sets up in every process explains it, both off by default and changing nothing in the output: `NATIVO_MARCADOR=si_hace_falta` keeps the recording marker in the process's own memory instead of a shared mapping when no library is loaded, and `NATIVO_ACTIVA=si_hace_falta` does not register the per-request hook when nothing needs it. Exploratory Latin square of the three (18 restarts × 8 rounds; rule fixed before measuring: an effect only if the interval excludes 1):

| CPU per request | Ratio |
|---|---|
| Marker in the process / extension | 1.007 [0.987–1.026] |
| No per-request hook / extension | 1.012 [0.998–1.026] |
| Server effect, control/base and nativo/base | 1.002 and 0.999 |

No effect of either switch was detected; the intervals still allow small effects, so this does not rule them out, but there was nothing for a confirmation campaign to confirm. Without hardware counters there is no way to look further on this laptop, so this local exploration is closed. `vps/` takes the same measurements, plus counters, to a Linux machine.

## Less inlining in the generated code (0.2.5)

In the simulator (callgrind, WordPress search, PHP with symbols), the 68 native functions replace about 40 M instructions of Zend with 31.9 M, but miss the simulated instruction cache on 2.5% of their instructions against 1.0% for `execute_ex`, and code-cache misses for the whole request rise from 3.60 M to 5.08 M (`pruebas/por-funcion.py`; groups add up to the total). The generated code is large: 200 KB of hot parts and 29 KB of `.cold` for 68 functions. Hypothesis, fixed before measuring together with its criteria: less inlining may give a better balance between instructions executed and pressure on the code cache.

- `inline-unit-growth` 400→100: same size (−0.005%). Below the 10% size threshold; dropped without a CPU campaign. `large-function-growth` 1000→100: same size too.
- gcc's normal `-O3` limits (no `--param`, same single C unit, same selection, its own PGO): 41% less code (141,867 against 239,255 bytes). Simulator: Drupal login 0.989 instructions / 0.988 estimated cycles; WordPress search 1.024 / 1.008 (more instructions, fewer code misses).
- CPU per request, Latin square of extension alone (E), current library (L) and the smaller one (M), 18 restarts × 8 rounds:

| CPU per request | Ratio |
|---|---|
| Smaller library / current library (M/L) | 1.003 [0.979–1.024] |
| Current library / extension alone (L/E) | 1.008 [0.997–1.022] |
| Smaller library / extension alone (M/E) | 1.007 [0.993–1.021] |

Inconclusive by the rule fixed beforehand: much less code, no CPU change detected. The simulator's large rise in code-cache misses does not show up as time on this laptop. Possible explanations, not demonstrated, are the op cache and instruction prefetching, which the simulator does not model; hardware counters on the VPS may help, without guaranteeing an answer. M/L does not show equivalence either: the interval runs from about 2.1% cheaper to 2.4% dearer. The smaller library stays as a reproducible experimental variant (`NATIVO_CFLAGS="-O3"` in `genera-pgo.sh`); the current one stays the default until memory and start-up are measured. 97,388 bytes less code is not yet less memory for the service. In this campaign the 68 functions did not repeat the small gain over the extension alone seen before (0.983 [0.967–0.999]).

## On a Linux VPS (0.2.5)

A borrowed KVM server, measured in isolation and wiped afterwards: 12 vCPU Intel Haswell (no TSX), 45 GB, Ubuntu 24.04, kernel 6.8, Docker limited to cores 4-11 (`cpuset`). The hypervisor exposes no hardware performance counters (no `cpu` PMU, no `arch_perfmon`), so the counter step was skipped. Precision was far better than on the laptop: overall CPU-per-request intervals of about ±0.3% in the main campaign (this width does not characterise every page, metric or possible bias). Each campaign used `vps/mide.sh` with the criteria fixed before measuring; results and raw data are kept outside the repository. Bounds below are unrounded where the decision depends on them (`pruebas/recalcula.py` recomputes them from the raw data with the same method).

| CPU per request, Latin square 18 × 8 | Ratio |
|---|---|
| Extension alone / stock PHP (E/P) | 0.99739 [0.99482–0.99988] |
| 68 native functions / stock PHP (L/P) | 1.019 [1.016–1.023] |
| 68 native functions / extension alone (L/E) | 1.02271 [1.02055–1.02496] |
| Smaller library / current library (M/L), separate campaign | 1.00008 [0.99621–1.00416] |
| Library loaded but nothing linked / extension alone (C/E) | 1.00299 [1.00053–1.00536] |
| 68 functions linked / loaded but nothing linked (L/C) | 1.023 [1.02067–1.02634] |

- **E/P**: 0.99739 [0.99482–0.99988]; the verdict by the rule fixed beforehand is «unresolved», because the rule required the interval to contain 1. The laptop's ~2% overhead did not appear. The interval suggests a small reduction in this campaign (its upper bound is very close to 1), without independent confirmation.
- **L**: the 68 native functions cost 2-3% more CPU than the extension alone (WordPress 3.5-4.4%, Drupal about 1%). On the laptop this was not visible (1.008 [0.997–1.022]).
- **M** (gcc's normal `-O3` limits, 41% less code): no effect detected against L, and it meets the 1.01 margin; memory and cold start show no range separation (L: 102.0 MB PSS and 1,604 ms CPU; M: 102.9 MB and 1,647 ms). This shows neither a regression nor a saving for M. By the decision rule fixed beforehand L stays and M stays documented. M does not rule out code size as a factor: this particular reduction produced no detectable change.
- **C** (`NATIVO_ENLAZA=no`, new and diagnostic only: the library is loaded and every function is looked up, but nothing is linked): about +0.3% per request for keeping the library loaded and looking up, about +2.3% for linking and running the native code. The second step holds most of the loss. This is not start-up cost (warm processes), and L/C includes entries, returns and the changed path, not only the native bodies.
- **Load** (`pruebas/carga-variantes.py`: 1, 2 and 4 workers on their own 4 CPUs, h and 2h clients, warm Drupal caches, 6 rounds of 20 s, 144 cells, no errors): E/P «no effect detected» in all six cells for CPU per request (0.991-1.007) and for requests per second at saturation. L/P and M/P: +2.5% to +5.2% CPU per request and 2% to 4.7% fewer requests per second; M/L no effect detected. p95 is descriptive only (it tends to be worse with L). The rotation of variants across six rounds was not fully balanced (P came first four times); the pattern is consistent, but a later campaign should use balanced blocks.
- **Memory and cold start**: similar values for E, L and stock PHP in these measurements (PSS about 102-103 MB with four workers; cold start about 1.5 s CPU).
- Output: the 25 routes identical to PHP in every campaign; in administration, only the pages that also change from PHP to PHP.

**Reading.** On this machine L replaces interpreter work without reducing total instructions appreciably (simulator: Drupal 1.012, WordPress 0.992) and raises simulated code-cache misses; the simulator's weighted cycle indicator already pointed the same way (1.024 and 1.021). Delegation by calls to Zend's handlers, the checks before falling back, and code layout are explanations still to be separated. In the counting library, many of the 68 functions run only 1-5 PHP instructions per call, and the most used one hands 32% of its instructions to Zend.

**Selection by benefit.** Thresholds fixed before looking at the figures (instructions per real call N, share delegated to Zend D, exits per call X): G1 N ≥ 64, D ≤ 10%, X ≤ 0.10; G2 N ≥ 128, D ≤ 5%, X ≤ 0.05. With the counters of the 68 functions over the measured routes (`vps/uso-68.txt`), both groups are empty: no candidate is favourable by this filter, so there was nothing to confirm on the VPS. This is limited to these groups and this model; it does not show that no subset could improve.

**What this means for use.** Stock PHP stays the reference. The extension alone showed no overhead here and stays an experimental configuration with no demonstrated saving on this server. Loading the 68-function library is not recommended: it cost 2-4% CPU on this machine. Fewer delegations to Zend and cheaper entry and exit are the priority hypotheses for future tests; this particular size reduction produced no detectable improvement. The selection is closed here, without relaxing the thresholds or searching other subsets on the same data.

## Loop profiler and two experiments (0.2.6, laptop container)

A sampling profiler (`opmelt.muestrea`, `pruebas/bucles.py`) records the PHP instruction, the PHP stack and the engine function at each CPU tick, then measures the time spent inside each PHP loop per route, with a resampled interval. Candidate rule fixed beforehand: at least 2% of a route, 2,000 samples, lower bound at least 1.5%.

- **WordPress**: one loop passes, `WP_Hook::apply_filters` (4-7% of each page). About 2% of the page is resolving the callback name again on every `call_user_func_array`.
- **Drupal**: no loop passes. Composer's class loader is 8-9% inclusive, mostly `file_exists` while it probes PSR-4 directories.

**Call cache (`opmelt.llamadas=1`, off by default).** It remembers, within a request, which function a plain global name resolves to; everything else goes to PHP's own code. The output was identical to PHP's, and 87% of lookups hit the cache. Rule fixed beforehand: upper bound of K/P below 0.99. **Result: a real but small saving, below the rule.** On the laptop K/E was 1.001 [0.990–1.012]. On the VPS (same 18 restarts, four WordPress pages, intervals about ±0.3%) K/E was 0.996 [0.993–0.999] and K/P 0.996 [0.994–0.999]: about 0.4%, not the 2% the profiler attributed to name resolution. What the profiler attributes to an instruction is not what removing it saves. It stays off by default.

**Optimised Composer autoloader in Drupal (configuration only, no Opmelt).** `composer dump-autoload --optimize` grows the class map from 99 to 6,569 classes, so most classes are found without touching the disk. The 25 routes gave identical output. Rule fixed beforehand: upper bound below 0.99. **Result: about 6% less CPU on stock PHP, confirmed on the VPS.** On the laptop 0.948 [0.935–0.960]; on the VPS the optimised map against the old one was 0.942 [0.939–0.945] over four uncached Drupal pages and 18 restarts (front 0.964, node 0.943, login 0.902, term 0.961). Control: the site's own (optimised) autoloader against the same map loaded through the switch, 1.000 [0.996–1.003]. Since 0.2.6 the test site uses the optimised autoloader (`docker/instala.sh`; `AUTOLOAD=sin` keeps the old one), so Drupal figures from before 0.2.6 are not directly comparable with later ones.

## The tuned engine on the VPS (0.3.0)

The tuned engine is PHP 8.5.13 rebuilt from the same source (`docker/motor.sh`). It uses the same `configure` options as the official image, plus profile-guided optimisation from the 25 routes and link-time optimisation (`PIE=1 LTO=1`). It is a separate PHP binary, not part of the extension. P is official PHP-FPM and Pm the tuned engine alone.

| Ratio (VPS, cores 4–11, 18 restarts × 8 rounds) | WordPress, four pages | Drupal, front page and login |
|---|---|---|
| Pm/P, tuned engine alone | **0.953 [0.950–0.956]** | **0.939 [0.933–0.944]** |

- WordPress uses 4.7% less CPU than with official PHP and Drupal 6.1% less.
- Each worker's resident memory is lower: 89,016 KB against 91,504 KB.
- **Who it is for.** The engine replaces the PHP binary, so it suits a server you control, not shared hosting. Its profile is trained on these routes; on other sites the gain may be smaller.

## 2 MB pages on the VPS (0.3.0)

`opmelt.paginas=2m` has been in the extension since 0.2.5. It moves PHP's code into 2 MB pages and does the same for OPcache's shared memory. Nothing in the system needs changing: the code goes through `MADV_HUGEPAGE`, with THP in `madvise`, the Ubuntu default, and OPcache through `MADV_COLLAPSE`. On the laptop its effect was unclear. P is official PHP-FPM and Eg the same PHP with the extension and 2 MB pages, nothing else. Rules fixed before measuring: upper bound of Eg/P below 0.99 in both sites. The 25 routes, the 6 measured pages and the redirects were identical.

| Eg/P (VPS, 18 restarts × 8 rounds) | WordPress, four pages | Drupal, front page and login |
|---|---|---|
| First run | **0.968 [0.965–0.971]** | **0.948 [0.944–0.952]** |
| Second run (next section) | 0.981 [0.978–0.985] | 0.958 [0.955–0.962] |
| Third run (next section) | 0.965 [0.962–0.968] | 0.957 [0.953–0.962] |

- **Result: the rule is met in the three runs.** Official PHP-FPM uses 2–4% less CPU on WordPress and 4–5% less on Drupal with nothing but the extension and one setting. Between runs the figure moves by about 1.5%, more than the intervals inside one run.
- Drupal gains most, probably because its time is spread over more of PHP's code and memory; the VPS has no hardware counters to confirm TLB misses.
- **Memory, the price.** PHP's peak per request does not change. The PSS of a master and its 4 workers grows by 5–6 MB. It is paid once per master and does not grow with the number of workers.
- **Who it is for.** It works on any Linux server where THP is not `never`, with any PHP application, and the setting can be switched on or off without touching anything else. The next section splits it into its two parts.
- **What was measured and what is published.** The 0.3.0 runs on the VPS used a build that also carried an experiment for WordPress (below), switched off in P, Pm, Eg, Et and Eo. The published extension was rebuilt without it and checked again in the laptop container (the 25 routes were identical, and PHP's peak memory was the same to within 0.2 KB per page). Its times were not measured again on the VPS.

## Functions rewritten by hand for one application: measured, not included (0.3.0)

Two WordPress functions that scan text were rewritten in Rust as an experiment, with results identical to PHP. WordPress pages used 5.1% less CPU (0.949 [0.948–0.951]) and Drupal did not change. Three more attempts on short functions gave nothing measurable (0.997 to 1.002): to match PHP exactly, including memory, the replacement had to repeat almost all of PHP's own work.

None of that code is in Opmelt. It only served one application and one version of it, and each function would have to be written and kept up to date by hand. Opmelt stays with what works for any PHP application.

What it taught: Rust pays when a function reads a lot of text and PHP creates thousands of small strings to do it. It does not pay in short functions.

## Which half of the 2 MB pages saves the CPU (VPS, 0.3.0)

`opmelt.paginas` now also takes `texto` (only PHP's code in 2 MB pages, variant Et) and `opcache` (only OPcache's memory, variant Eo). `vps/paginas-partes.sh` measured each part against official PHP-FPM, with Eg (both parts) in the same run, and then memory, start-up, several pools and several masters. `vps/poca-memoria.sh` measured a cold pass with normal and with low memory. Hypotheses fixed before measuring: Drupal Eo/P 0.955–0.97 and Et/P 0.98–0.995; WordPress, both 0.975–0.99. Rule for a cheap option, fixed beforehand: in both sites, upper bound below 0.99, Eg with a clear saving, the lower bound of the share of Eg's saving it keeps at least 75%, and at most half of Eg's memory cost.

Before measuring, the 25 routes (code, redirect target without following it, and body), the 6 measured pages and the redirects were identical with 2 MB pages in the code, in OPcache and in both; and PHP's peak per request was identical to official PHP on all 6 pages (the settings are no longer INI entries; see CHANGELOG).

| Ratio (VPS, 18 restarts × 8 rounds) | WordPress, four pages | Drupal, front page and login |
|---|---|---|
| Eo/P, OPcache only | **0.983 [0.981–0.985]** | **0.970 [0.966–0.973]** |
| Eg/P in the same run | 0.981 [0.978–0.985] | 0.958 [0.955–0.962] |
| share of Eg's saving kept by Eo | 91.5% [81.3–108.2] | 73.3% [62.6–84.7] |
| Et/P, code only | 0.996 [0.993–0.999] | 0.996 [0.991–1.000] |
| Eg/P in the same run | 0.965 [0.962–0.968] | 0.957 [0.953–0.962] |
| share of Eg's saving kept by Et | 10.8% [1.4–18.7] | 9.8% [−0.8–19.7] |

- **Result: the saving comes from OPcache's memory, not from PHP's code.** Moving only PHP's code gives about a tenth of the saving (Et misses 0.99 in both sites). Moving only OPcache keeps 92% of it in WordPress and 73% in Drupal; in Drupal the code part adds 0.2–0.9% on top (Eo/Eg 1.002–1.009).
  - Eo meets the time rule in WordPress, not in Drupal (73% < 75%), so as a cheap option it does not meet the rule fixed beforehand.
  - In WordPress, Eg/P was 0.981 in one run and 0.965 in the other, and 0.968 in the run before.
- **Memory** (PSS + SwapPss of the master and 4 workers, only that server running, 4 starts per variant in a Latin order; SwapPss 0 in all):

  | | Cost against P |
  |---|---|
  | Et, code only | +3.3 MB |
  | Eo, OPcache only | +2.9 MB (half of Eg's: meets the memory rule) |
  | Eg, both | +5.9 MB |
  | Eg, three pools of 4 workers in one master | +5.5 MB (per master, not per pool) |
  | Eg, three separate masters (the three servers with the same variant) | +27.0 MB (4.6 times one master) |

  With several masters the code copy is what multiplies: each master copies PHP's code (8 MB) into private memory, while with official PHP the masters share those pages from the file. The VPS kernel (Ubuntu 6.8) cannot keep a file's code in 2 MB pages (`CONFIG_READ_ONLY_THP_FOR_FS` is not set) and has THP off for shared memory, so there is no cheap way to share that copy. Eo with several masters was not measured; it should cost about 2.9 MB per master, because each master already has its own OPcache.
- **Start-up** (only the measured server, 10 starts per site and variant, alternating; medians): Eg against P, 51 ms of CPU to start against 44 ms, the four workers there after 108 ms against 99–103 ms, and the first page with an empty OPcache 677 ms against 667 ms (WordPress) and 808 ms against 772 ms (Drupal). No threshold was crossed (+20 ms of CPU, +50 ms, +10%).
- **Cold pass** (`vps/poca-memoria.sh`: just after each start, OPcache empty, the 25 routes with 4 requests at a time, 3 alternating pairs; the responses compared with official PHP; same workers before and after): with normal memory Eg took 1.042 times as long as P (1.51 s against 1.45 s) and its slowest request 1.043 times; rule (at most 1.10 and 1.25): met. OPcache moves to 2 MB pages while it fills, holding OPcache's lock: in each pass 26 calls succeed and 11 fail with `EINVAL` (the empty part of the interned strings buffer), taking about 0.1 s in all. That is the price of a cold start.
- **Low memory: no conclusion.** With the container limited to what it used plus 256 MB, and later plus 16 MB with the file cache counted, no pass showed pressure: each restart frees the OPcache of the three servers. With a filler process taking all free memory except a margin, 100 MB of margin was not enough (the kernel killed the filler during the pass) and 125 MB or 150 MB gave no pressure. Without swap, almost all a cold pass needs (OPcache and the workers) cannot be reclaimed, so this machine has no range of gradual pressure, for P or for Eg. In every attempt the responses were identical and Eg stayed within the rule (1.02–1.09 against P).
- **Recommendation.** For a server with one PHP-FPM master: `opmelt.paginas=2m` (5–6 MB for 2–5% less CPU) or `opmelt.paginas=opcache` (half the memory, most of the saving in WordPress, about three quarters in Drupal). With several masters on the same machine, `opcache`, because the code copy costs about 8 MB per master for a tenth of the saving. They stay off by default.
- Reviewed in rounds 52–54 (low-memory test that could pass without pressure, OOM counted from the wrong moment, the limit not checked after restoring, comparison of redirects and 5xx, the cursor of the collapses per worker, the share without its interval, start-up order, and more): all fixed before or during the run; where the run had already started, the summary was recalculated from the raw data.

## Measuring

- Speed changes each time PHP restarts, because the process lands in different memory. Repeating requests does not average that out; restarting does.
- Always include PHP measured against itself. On a single page it varied by up to 10%.
- Drupal keeps working after the response is sent (`fastcgi_finish_request`). CPU read when the response arrives misses that work.
- A core that sleeps between requests adds noise. `pruebas/repite.py` keeps it awake with an idle-priority loop.
- Swap the variants between the two servers in a second campaign: in the cache runs, whichever variant sat on the «nativo» server came out about 2% cheaper.
- `repite.py` now saves every request's CPU (per restart, page and server) to `/obra/datos`, so intervals can be recomputed later.
- When training the engine, the FPM worker exits without writing its profile. It has to be asked to (`__gcov_dump`), and `sum_max` must not be zero.

## A bottleneck detector for any PHP application (0.3.0)

`opmelt.detecta` samples the PHP stack every 5 ms of CPU and times the waits inside PHP's own functions that talk to the outside. `detector/informe.php` turns that into a list of what to look at first, each with a ceiling.

**What it says about the test sites** (25 routes, 20 rounds, Drupal's page caches emptied before each round, MariaDB in another container on the same laptop):

- **Drupal:** about 45% of the time is waiting for the database, mostly many small cache writes, which is what emptying the caches causes. `PDOStatement::execute()` is another 17% of the CPU and `unserialize()` 8%.
- **WordPress:** 13% waiting for the database. The rest is spread out: the largest function, `WP_Hook::apply_filters`, has 6% of the CPU in its own code.
- **Neither has a loop of numbers above 5% of the CPU**, so native code would hardly be noticed. That agrees with everything measured before.

**Cost.** Rule fixed before measuring: upper bound of D/E at most 1.03 (D is the extension with the detector on, E the extension alone). **On the laptop the rule was missed by a little.** Four pages, 18 restarts × 8 rounds: D/E 1.015 [1.000–1.032], D/P 1.011 [1.001–1.022]. That was the laptop. **On the VPS, with 40 restarts, the rule is met:** D/E 1.020 [1.017–1.022] (about 3% on Drupal, 0.7% on WordPress), while the extension alone costs nothing (0.999 [0.996–1.002] against PHP). Resident memory per worker: 91,432 KB with the detector, 89,952 KB without it, 89,816 KB with plain PHP. PHP's peak per page does not change.

**From a finding to native code.** On a small program with two loops of numbers, text, arrays and objects (`pruebas/calculo.php`), the detector picked the two loops and the recompiler converted only those. The first try was slower than PHP (372 ms against 352 ms): `$i % $j` between two variables was handed back to PHP on every turn. With that operation and other missing ones done inline, the program takes 115 ms against 194 ms (another run, 104 against 203; medians of 9, alternating), with the same output. By loop, native code took 20–60% less time.

**A bug the review found.** Zend frees the code of an `include` or `eval()` an instant before it leaves that frame. A signal landing there could have read freed memory. In that frame the detector now reads only the fields that are still valid, and follows pointers only into OPcache's memory, which is not freed. It never crashed in the tests, before or after.

**Limits.** Percentages come from samples, and the report gives their margin. "Waiting" is wall time minus CPU, so it includes time when a busy server did not let PHP run. A process created with `pcntl_fork()` is not recorded. A call during which another fiber ran is not counted as a wait. An ordinary name in an address stays in the file.

## Native code with numbers in registers (0.3.0, VPS)

Until now the native code read and wrote every value in PHP's own memory, with its type, on every operation. The new version (`recomp/src/registros.rs`) keeps the numbers of a loop in C variables, so gcc can put them in registers. It is a second version of the loop inside the same function. When something is not what it assumed (another type, an overflow, a warning, a reference), it writes everything back and goes on in the ordinary version of that same instruction. Nothing is changed before that jump.

It assumes integers first; after several failures it moves to decimals, then to "any number", then to string keys, and in the end it switches itself off for that function.

**Rules fixed before measuring:** the same output as PHP everywhere; upper bound under 0.50 to say "twice as fast as PHP"; upper bound under 1.00 to say it beats PHP's JIT.

All on the VPS (Haswell, one core), 15 alternating runs, PHP 8.5.13, every function of the program converted. The JIT is PHP's tracing JIT. Medians in milliseconds; lower is better.

**Programs of this project (`pruebas/general/numeros.php`): 0.251 [0.250–0.253] against PHP, 0.527 [0.524–0.529] against the JIT**

| Test | PHP ms | Opmelt ms | JIT ms | Opmelt / PHP | Opmelt / JIT |
|---|---:|---:|---:|---|---|
| `primos` | 271.84 | 59.05 | 129.24 | 0.217 [0.215–0.219] | 0.457 [0.454–0.461] |
| `criba` | 160.07 | 65.62 | 67.28 | 0.410 [0.392–0.434] | 0.975 [0.922–1.036] |
| `matriz` | 54.73 | 16.99 | 15.17 | 0.310 [0.307–0.315] | 1.120 [1.101–1.147] |
| `mandelbrot` | 40.94 | 7.42 | 10.29 | 0.181 [0.179–0.182] | 0.721 [0.718–0.724] |
| `fibonacci` | 58.32 | 6.65 | 23.22 | 0.114 [0.113–0.115] | 0.286 [0.284–0.289] |
| `ackermann` | 23.75 | 6.13 | 13.34 | 0.258 [0.257–0.260] | 0.460 [0.455–0.463] |
| `mcd` | 54.50 | 21.64 | 37.61 | 0.397 [0.395–0.401] | 0.575 [0.573–0.580] |
| `ordena` | 71.52 | 20.30 | 24.32 | 0.284 [0.281–0.289] | 0.835 [0.823–0.841] |
| `suma_texto` | 31.12 | 3.08 | 20.47 | 0.099 [0.098–0.100] | 0.150 [0.148–0.151] |
| `palabras` | 22.89 | 1.65 | 10.92 | 0.072 [0.071–0.073] | 0.151 [0.149–0.153] |
| `distancia` | 71.47 | 12.32 | 19.66 | 0.172 [0.171–0.175] | 0.627 [0.620–0.632] |
| `cuerpos` | 41.99 | 10.50 | 36.92 | 0.250 [0.246–0.254] | 0.284 [0.278–0.289] |
| `azar` | 71.37 | 32.07 | 36.80 | 0.449 [0.444–0.458] | 0.871 [0.859–0.895] |
| `vida` | 52.29 | 12.10 | 23.55 | 0.231 [0.228–0.233] | 0.514 [0.507–0.519] |
| `factura` | 18.48 | 8.85 | 11.49 | 0.479 [0.474–0.490] | 0.770 [0.757–0.788] |
| `plantilla` | 29.24 | 29.26 | 26.38 | 1.001 [0.955–1.033] | 1.109 [1.058–1.124] |

**`Zend/bench.php`: 0.282 [0.279–0.284] and 0.777 [0.771–0.783]; the whole program, 0.271 and 0.756**

| Test | PHP ms | Opmelt ms | JIT ms | Opmelt / PHP | Opmelt / JIT |
|---|---:|---:|---:|---|---|
| `simple` | 7.35 | 0.80 | 1.47 | 0.108 [0.107–0.110] | 0.541 [0.537–0.553] |
| `simplecall` | 3.53 | 0.45 | 0.69 | 0.126 [0.123–0.128] | 0.642 [0.627–0.655] |
| `simpleucall` | 3.53 | 0.44 | 0.68 | 0.125 [0.122–0.126] | 0.643 [0.624–0.649] |
| `simpleudcall` | 3.52 | 0.44 | 0.68 | 0.125 [0.124–0.125] | 0.643 [0.626–0.654] |
| `mandel` | 25.47 | 6.53 | 7.09 | 0.257 [0.254–0.258] | 0.921 [0.913–0.926] |
| `mandel2` | 38.57 | 7.71 | 8.18 | 0.200 [0.195–0.201] | 0.942 [0.933–0.947] |
| `ackermann(7)` | 15.53 | 4.04 | 10.20 | 0.260 [0.250–0.263] | 0.396 [0.393–0.415] |
| `ary(50000)` | 5.69 | 5.17 | 4.76 | 0.909 [0.896–0.926] | 1.087 [1.063–1.110] |
| `ary2(50000)` | 3.82 | 3.50 | 3.29 | 0.915 [0.901–0.932] | 1.063 [1.017–1.080] |
| `ary3(2000)` | 35.44 | 6.58 | 6.77 | 0.186 [0.182–0.210] | 0.973 [0.956–1.096] |
| `fibo(30)` | 48.33 | 6.22 | 21.88 | 0.129 [0.112–0.130] | 0.284 [0.282–0.287] |
| `hash1(50000)` | 7.48 | 7.20 | 6.37 | 0.962 [0.924–0.995] | 1.129 [1.095–1.171] |
| `hash2(500)` | 7.41 | 6.82 | 4.97 | 0.919 [0.841–0.932] | 1.371 [1.255–1.398] |
| `heapsort(20000)` | 18.91 | 6.41 | 9.27 | 0.339 [0.336–0.342] | 0.691 [0.680–0.699] |
| `matrix(20)` | 19.40 | 4.27 | 5.57 | 0.220 [0.219–0.222] | 0.767 [0.753–0.772] |
| `nestedloop(12)` | 18.55 | 3.84 | 3.87 | 0.207 [0.202–0.210] | 0.992 [0.983–1.006] |
| `sieve(30)` | 9.75 | 2.62 | 3.01 | 0.269 [0.261–0.272] | 0.869 [0.858–0.882] |
| `strcat(200000)` | 4.70 | 2.90 | 3.06 | 0.618 [0.582–0.638] | 0.949 [0.945–0.984] |

**`Zend/micro_bench.php`: 0.270 [0.269–0.271] and 0.924 [0.922–0.927]; the whole program, 0.455 and 0.972**

| Test | PHP ms | Opmelt ms | JIT ms | Opmelt / PHP | Opmelt / JIT |
|---|---:|---:|---:|---|---|
| `empty_loop` | 20.13 | 3.08 | 3.27 | 0.153 [0.152–0.157] | 0.941 [0.923–0.967] |
| `func()` | 20.09 | 3.08 | 3.17 | 0.153 [0.150–0.155] | 0.970 [0.949–0.979] |
| `undef_func()` | 20.10 | 3.04 | 3.18 | 0.151 [0.151–0.153] | 0.957 [0.945–0.969] |
| `int_func()` | 20.13 | 3.06 | 3.16 | 0.152 [0.149–0.154] | 0.969 [0.963–0.985] |
| `$x = self::$x` | 53.86 | 24.56 | 10.05 | 0.456 [0.449–0.461] | 2.444 [2.391–2.466] |
| `self::$x = 0` | 41.21 | 12.24 | 30.06 | 0.297 [0.291–0.301] | 0.407 [0.400–0.413] |
| `isset(self::$x)` | 42.15 | 10.55 | 30.08 | 0.250 [0.245–0.253] | 0.351 [0.346–0.354] |
| `empty(self::$x)` | 51.39 | 12.23 | 38.81 | 0.238 [0.234–0.242] | 0.315 [0.310–0.320] |
| `$x = Foo::$x` | 52.18 | 22.77 | 10.34 | 0.436 [0.430–0.442] | 2.202 [2.180–2.221] |
| `Foo::$x = 0` | 39.12 | 13.35 | 26.59 | 0.341 [0.335–0.349] | 0.502 [0.496–0.507] |
| `isset(Foo::$x)` | 40.34 | 8.84 | 28.16 | 0.219 [0.216–0.221] | 0.314 [0.311–0.316] |
| `empty(Foo::$x)` | 49.24 | 12.16 | 37.16 | 0.247 [0.245–0.251] | 0.327 [0.324–0.331] |
| `self::f()` | 20.14 | 3.05 | 3.27 | 0.151 [0.150–0.153] | 0.932 [0.929–0.946] |
| `Foo::f()` | 20.16 | 3.07 | 3.20 | 0.152 [0.150–0.154] | 0.958 [0.950–0.970] |
| `$x = $this->x` | 43.71 | 24.52 | 7.01 | 0.561 [0.554–0.566] | 3.496 [3.479–3.539] |
| `$this->x = 0` | 41.88 | 12.37 | 16.02 | 0.295 [0.289–0.299] | 0.773 [0.764–0.785] |
| `$this->x += 2` | 66.98 | 15.94 | 10.86 | 0.238 [0.236–0.242] | 1.468 [1.455–1.483] |
| `++$this->x` | 59.43 | 13.93 | 10.72 | 0.234 [0.230–0.236] | 1.299 [1.288–1.316] |
| `--$this->x` | 58.77 | 14.27 | 10.61 | 0.243 [0.237–0.245] | 1.345 [1.334–1.361] |
| `$this->x++` | 59.54 | 13.98 | 10.60 | 0.235 [0.232–0.236] | 1.319 [1.307–1.324] |
| `$this->x--` | 59.83 | 14.29 | 10.64 | 0.239 [0.237–0.245] | 1.343 [1.331–1.366] |
| `isset($this->x)` | 55.20 | 13.10 | 43.05 | 0.237 [0.233–0.239] | 0.304 [0.302–0.307] |
| `empty($this->x)` | 62.66 | 14.18 | 49.67 | 0.226 [0.224–0.230] | 0.285 [0.282–0.291] |
| `$this->f()` | 81.97 | 33.28 | 35.83 | 0.406 [0.402–0.414] | 0.929 [0.925–0.947] |
| `$x = Foo::TEST` | 68.20 | 59.50 | 43.84 | 0.872 [0.867–0.894] | 1.357 [1.346–1.389] |
| `new Foo()` | 211.58 | 218.29 | 170.96 | 1.032 [0.998–1.080] | 1.277 [1.254–1.340] |
| `$x = TEST` | 37.99 | 22.86 | 8.23 | 0.602 [0.592–0.611] | 2.778 [2.749–2.815] |
| `$x = $_GET` | 74.88 | 66.74 | 52.13 | 0.891 [0.876–0.904] | 1.280 [1.252–1.292] |
| `$x = $GLOBALS['v']` | 64.34 | 59.95 | 43.42 | 0.932 [0.910–0.944] | 1.381 [1.346–1.400] |
| `$x = $hash['v']` | 20.08 | 3.07 | 3.31 | 0.153 [0.151–0.159] | 0.928 [0.919–0.966] |
| `$x = $str[0]` | 20.06 | 3.06 | 3.19 | 0.153 [0.150–0.159] | 0.959 [0.951–0.998] |
| `$x = $a ?: null` | 20.14 | 3.10 | 3.17 | 0.154 [0.151–0.156] | 0.979 [0.953–0.993] |
| `$x = $f ?: tmp` | 20.21 | 3.07 | 3.18 | 0.152 [0.149–0.153] | 0.966 [0.952–0.974] |
| `$x = $f ? $f : $a` | 20.15 | 3.08 | 3.17 | 0.153 [0.151–0.158] | 0.972 [0.954–0.993] |
| `$x = $f ? $f : tmp` | 20.18 | 3.08 | 3.17 | 0.153 [0.151–0.155] | 0.973 [0.962–0.984] |

The three upper bounds against PHP are under 0.50 and the three against the JIT are under 1.00, so both rules are met on average. Not in every test: the JIT is faster in 19 of the 69.

**What does not improve.** Creating objects, filling arrays (`ary`, `hash1`, `hash2`), reading globals and class constants, and templates that are mostly PHP's own functions (`plantilla`) stay close to PHP. Reading or adding to an object property is 2–4 times faster than PHP but slower than the JIT, which checks the object once per loop while Opmelt checks it every time.

**On real pages.** Rule fixed before measuring: it helps if the upper bound of L/E is under 1.00, and gets in the way if the lower bound is over 1.00. A library with only the functions of Drupal and WordPress that have loops or calculations (793 of 24,863; 21.6 MB, 5.6% of the loaded opcodes) gave the same 25 pages and **used 4.5% more CPU than the extension alone** (1.045 [1.043–1.046], 40 restarts): 3.1% and 2.6% on the two Drupal pages, 6.3% and 5.9% on the two WordPress pages. The extension alone cost nothing (1.000 [0.998–1.001]). These pages have many short loops over a few elements, so there is little to win in each, and every entry and exit moves the values between PHP's memory and the registers. That is the likely cause, not a measured one. The answer for a site like these is not to use a native library.

**Where the 4.5% comes from, and a version that avoids most of it (0.3.1).** Counted with callgrind on the WordPress front page, against the extension alone: the 0.3.0 library runs 1.3% more instructions but has 40% more instruction-cache misses. It converted whole functions, in up to five versions, and always entered them, even when the loop ran twice. With `--solo-bucles` only loops are converted and everything starts in PHP. Each loop keeps a score: a fast pass right after another adds one; entering the loop again from elsewhere takes 60 away, because bringing its code into the processor's cache probably costs more than a few passes can save (a likely cause, not a measured one: callgrind simulates the cache, and the VPS has no hardware counters). The score is an estimate from how often the loop repeats; the two speeds are not compared. Some short functions that only calculate are converted too, and inner loops go with the outer one that was accepted. At +2,000 the loop moves to native code; at −600 on a web server (−60,000 on the command line) it gets PHP's own handler back. All the server's processes share the verdict.

Measured on the VPS as CPU per request against the extension alone, average of the four pages, 42 restarts. The rule fixed beforehand was an upper bound of 1.01 or less.

| Library | 5 warm-up visits | 60 warm-up visits | Library size | Server memory (PSS) |
|---|---|---|---:|---:|
| 0.3.0 | 1.047 [1.045–1.049] | not measured | 21.6 MB | +17% |
| 0.3.1, first design | 1.011 [1.009–1.013] | 1.011 [1.009–1.013] | | |
| 0.3.1, second design | 1.005 [1.003–1.008] | 1.004 [1.003–1.006] | 11.2 MB | +10% |
| 0.3.1, final | **1.003 [1.001–1.005]** | **1.004 [1.002–1.007]** | 28.3 MB | +27% |
| 0.3.2 (fixes) | 1.004 [1.001–1.006] | 1.005 [1.003–1.006] | 28.3 MB | +26% |

The first design missed the rule. The second met it: it asked for 2,000 consecutive passes at under 1 µs each and, on a web server, gave up on a very slow loop after 100. The final one replaces those time limits with the score and converts far more kinds of loops, at the same CPU cost and with more memory: 22 MB per server, almost all of it the library's own code. **The memory rule was not met**: it asked for no more PSS than the 0.3.0, and it was 27% against 17%. The 0.3.0 library was not measured again in the same rotations, so that comparison is between campaigns. The peak memory of each request barely changes (25,796.4 KB against 25,796.8 KB, sum of the four pages). It does not make these pages faster; it nearly stops getting in the way.

**Everyday programs.** The 0.3.0 kept numbers in registers and went back to PHP for almost everything else. The 0.3.1 also handles rows, strings, arrays and objects inside a loop: `foreach` over rows, destructuring, `??`, `isset`, `switch`, `match`, `unset`, interpolated strings, and storing any value in a variable, an array or a property. Values are read in place instead of copied.

To know whether that helps with code nobody had tuned for, two sets of programs were written separately and kept unread until the code was finished. The first exam went badly: 0.562 of PHP's time where the previous version took 0.526. Whole functions were being chosen, so one unsuitable loop kept the good ones of the same function in PHP. Loops are now chosen one by one, which gives 0.511 on that set, but by then it was no longer unseen, so a second one was written. The rule was to claim an improvement only if the two intervals did not touch.

| Programs, time against PHP | Before | 0.3.1 | 0.3.1 against PHP's JIT |
|---|---|---|---|
| Second exam, 14 everyday programs, unseen | 0.955 [0.939–0.968] | **0.877 [0.872–0.884]** | 1.186 [1.176–1.198] |
| 11 programs used while developing | 0.850 | 0.625 [0.615–0.632] | 1.040 [1.025–1.052] |
| 16 programs with loops of their own | 0.241 [0.240–0.243] | 0.245 [0.243–0.246] | 0.513 [0.510–0.516] |
| `Zend/bench.php` | 0.287 [0.286–0.289] | 0.282 [0.280–0.284] | 0.787 [0.780–0.796] |

The unseen set is the fair one: 12% less time than PHP on average, nearly all of it from five programs (0.53 to 0.82). One gains a little (0.955 [0.944–0.992]), two are slower than PHP (1.071 [1.021–1.093] and 1.065 [1.043–1.098]) and six show no clear difference. PHP's own JIT is still faster in 12 of the 14. The average describes these 14 programs; it is not a forecast for others.

**What the reviews found.** Comparing with PHP on hand-written cases and on random programs was not enough. A read-only review found that global variables changed by a loop at the end of a file were not written back before a shutdown function ran. A second one, which wrote its own programs with classes, found four more: a static property passed as an argument to a function not yet known crashed the process; a non-static method called statically stopped throwing `Error` after the first time; `empty()` of a property holding `NAN` raised its warning in the middle of native code; and two methods with the same body and different return types shared one check. Those five are fixed and are now tests (`cierre.php`, `revision.php`), and the random generator writes classes too (`clases.py`). None of those five was ever in a published version. Rows and objects brought four more, found by another read-only review and not by the random programs: an endless loop when two loops overlap (`continue 2`), an array that ended up inside itself (`$this->e['h'][] = $this->e`), a `foreach` value changed through a reference, and `$a['k'] = $b` with `$b` a reference to the same array. They are fixed and are tests too.

**Faults that were published, fixed in 0.3.2.** Two more read-only reviews, made after 0.3.1 was out, found faults in published versions. All of them need a native library; the extension alone is not affected.

- **Since 0.3.0:** the result of a function that returns by reference (`function &f() { … }`) was read as an ordinary value inside a native loop and the reference was never released. Two copies of an array could keep sharing an element, so changing one changed the other, and in some cases memory grew on every pass.
- **In 0.3.1:** an array stored inside itself through another reference to it (`$a[] = $b[0]`, where `$b[0]` is `$a`) came out wrong; `foreach ($rows as [$x, $y])`, when the row was a reference to `$x`, read the second value from the wrong row; `isset($a[$i]->x)` and `empty()` held on to the object, so its destructor ran late and its memory was not released; and an integer key was turned into an address before checking that it was inside the array (no wrong result was seen from this one).

The random programs had missed them because they did not write those forms. They write more of them now, and each fault that gave a wrong result has its own case in `revision.php`, which fails with the 0.3.1 generator. PHP's own test suite had not been repeated for 0.3.1; it was not tried whether it would have caught them.

**Speed after the fixes.** Same VPS and same method, another campaign:

| Programs | 0.3.2 against PHP | 0.3.2 against the JIT |
|---|---|---|
| 14 everyday programs | 0.888 [0.880–0.893] | 1.201 [1.192–1.213] |
| 11 programs used while developing | 0.626 [0.619–0.631] | 1.030 [1.021–1.041] |
| 10 programs of the first exam | 0.502 [0.498–0.508] | 0.895 [0.886–0.910] |
| 16 programs with loops of their own | 0.248 [0.246–0.250] | 0.518 [0.514–0.523] |
| `Zend/bench.php`, average of 18 tests | 0.286 [0.284–0.288] | 0.798 [0.791–0.804] |
| `Zend/bench.php`, whole program | 0.277 [0.274–0.280] | 0.761 [0.752–0.771] |
| `Zend/micro_bench.php`, average of 35 tests | 0.265 [0.264–0.266] | 0.906 [0.901–0.909] |
| `Zend/micro_bench.php`, whole program | 0.439 [0.435–0.445] | 0.943 [0.930–0.950] |

Most sets are about 1% slower than in 0.3.1 and the first exam is 2% faster. The two versions were not measured in the same rotations, so this does not say what the fixes cost. In the everyday programs, three are clearly slower than PHP (1.090, 1.070 and 1.023) instead of two.

**One known difference.** If PHP hits `memory_limit` inside a native loop, the backtrace of the fatal error can show an argument with the value it had before the function changed it.

**Checks of 0.3.1:** with the loops forced to native, forced to PHP, switching back and forth, and by default: the hand-written cases and 246 random programs; forced to native, 136,525 edge cases of arithmetic; and 25 pages of Drupal and WordPress eight times: all identical to PHP (the pages after normalising the values that change on every request). Valgrind found no invalid access, and no memory lost that PHP alone does not lose. PHP's own test suite was not repeated with it.

**Checks of 0.3.2:** the same ones, with 426 random programs, all identical to PHP. PHP's own test suite: 14,535 tests pass and 8 do not (4 fail and 4 are broken), the same ones as with plain PHP, with every function converted (21,523) and with only the loops, always native. 168 of the tests turn on the JIT or the OPcache file cache; there Opmelt switches itself off and prints a warning, and that line was removed before comparing. Valgrind, on `revision.php`, `valores.php` and eight random programs: no invalid access, and exactly the bytes PHP alone loses. Not checked: the PHP packages of Ubuntu 24.04 and Debian 12 (tried with 0.3.0 only), and whether the shared scores of the loops could overlap other tables of the library, which the extension does not verify when it loads one.
