#!/usr/bin/env python3
# Perfil de CPU por muestreo: en que codigo se va el procesador de cada pagina. Los tres servidores de repite.py: base (PHP oficial), control y nativo.
# perfil-cpu.py <reinicios> <vueltas> <biblioteca|-> [VAR=valor ...]   (las mismas variables que repite.py; F=frecuencia de muestreo, 999 por defecto)
# Por cada reinicio, pagina y servidor (en orden al azar): vueltas sin perf y con perf (cpu-clock) sobre el unico trabajador, alternando cual va antes.
# PILAS=dwarf graba tambien las pilas (con NATIVO_PAGINAS=4k en ENV_JIT y ENV_NATIVO, o perf no puede desenrollar el texto remapeado).
# Deja en /obra/perfil-cpu/ los .data, el mapa de memoria del trabajador y el procesador de cada peticion; el reparto lo hace perfil-cpu-informe.py.
import atexit, json, os, random, signal, subprocess, sys, time
R, N, L = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]; E = dict(x.split('=', 1) for x in sys.argv[4:])
sys.argv = [sys.argv[0], '0', '0', L] + sys.argv[4:]
import repite as rp   # importado solo prepara el entorno, las funciones y la vela
rp.env['USUARIO'] = 'root'   # perf necesita poder seguir al trabajador
D = E.get('DIR', '/obra/perfil-cpu'); os.makedirs(D, exist_ok=True); F = E.get('F', '999')
for k in range(R):
    subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=rp.env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL, check=True); time.sleep(1)
    for n in rp.S:
        for nom, w, r in rp.casos:
            for _ in range(int(E.get('CALIENTA', 5))): rp.pide(rp.S[n][w], r)
    rp.comprueba(k); H = {n: rp.hijo(n) for n in rp.S}
    for nom, w, r in rp.casos:
        o = list(rp.S); random.shuffle(o)
        for n in o:
            def vueltas():
                t = []
                for i in range(N):
                    if w == 0: subprocess.run(rp.DB, check=True)
                    a = rp.cpu(H[n]); rp.pide(rp.S[n][w], r); t.append(rp.cpu(H[n]) - a)
                return t
            f = f'{D}/{n}-{nom.replace(" ", "_")}-{k}'; sin = vueltas() if k % 2 == 0 else None
            def us(): x = open(f'/proc/{H[n]}/stat').read().rsplit(')', 1)[1].split(); return int(x[11]), int(x[12])   # utime, stime en ticks
            p = subprocess.Popen(['perf', 'record', '-q', '-e', 'cpu-clock', '-F', F] + (['--call-graph', E['PILAS']] if E.get('PILAS') else []) + ['-p', H[n], '-o', f + '.data'], stderr=open(f + '.err', 'w')); time.sleep(.5)
            u0 = us(); con = vueltas(); u1 = us(); p.send_signal(signal.SIGINT); p.wait(); time.sleep(.2)
            assert p.returncode in (0, -2, 130) and os.path.getsize(f + '.data') > 0, ('perf fallo', f, p.returncode, open(f + '.err').read())
            if sin is None: sin = vueltas()
            open(f + '.maps', 'w').write(open(f'/proc/{H[n]}/maps').read())
            json.dump({'sin_perf': sin, 'con_perf': con, 'pid': H[n], 'usuario_sistema_ticks': [u1[0] - u0[0], u1[1] - u0[1]], 'antes': 'sin_perf' if k % 2 == 0 else 'con_perf', 'lib': rp.env['LIB'] if n == 'nativo' else ''}, open(f + '.cpu', 'w'))
        print(f'reinicio {k} {nom}', flush=True)
