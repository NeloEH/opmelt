import subprocess, sys, re
h = c = o = 0
for l in subprocess.run(['nm', '-S', sys.argv[1]], capture_output=True, text=True).stdout.splitlines():
    v = l.split()
    if len(v) != 4: continue
    s = int(v[1], 16)
    if re.match(r'F[0-9a-f]{16}\.cold', v[3]): c += s
    elif re.match(r'F[0-9a-f]{16}$', v[3]): h += s
    elif v[3].startswith('r_'): o += s
n = int(sys.argv[2]) if len(sys.argv) > 2 else 1
print(f'caliente {h:,} ({h/n:.0f} B/instr)  frio {c:,} ({c/n:.0f})  apoyo {o:,}')
