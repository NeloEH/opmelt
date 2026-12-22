#!/usr/bin/env python3
# unibles.py : de las llamadas reales (uso.txt), cuantas van a funciones cortas y sin efectos, que se podrian unir a quien las llama.
import collections, re
nom = {int(m[2]): m[1] for m in re.finditer(r'#define ZEND_(\w+)\s+(\d+)$', open('/usr/local/include/php/Zend/zend_vm_opcodes.h').read(), re.M) if not m[1].startswith('VM_')}
rot = lambda x, r: ((x << r) | (x >> (64 - r))) & (2**64 - 1)
uso = collections.Counter(); ins = collections.Counter()
for l in open('/obra/uso.txt'):   # columnas: id entradas instrucciones llamadas ...; «llamadas» (la 4.a) son las llamadas PHP reales
    v = l.split()
    if v[0] != 'rt': uso[v[0]] += int(v[3] if len(v) > 3 else v[1]); ins[v[0]] += int(v[2])
PURA = set('NOP RECV RECV_INIT RETURN FETCH_OBJ_R FETCH_OBJ_IS FETCH_DIM_R FETCH_DIM_IS ISSET_ISEMPTY_CV ISSET_ISEMPTY_PROP_OBJ ISSET_ISEMPTY_DIM_OBJ TYPE_CHECK IS_IDENTICAL IS_NOT_IDENTICAL IS_EQUAL IS_NOT_EQUAL IS_SMALLER IS_SMALLER_OR_EQUAL JMP JMPZ JMPNZ JMPZ_EX JMPNZ_EX BOOL BOOL_NOT QM_ASSIGN COALESCE FETCH_CONSTANT FETCH_CLASS_CONSTANT VERIFY_RETURN_TYPE COUNT STRLEN FREE FETCH_THIS ADD SUB MUL BW_AND BW_OR JMP_SET INSTANCEOF IN_ARRAY JMP_NULL FETCH_STATIC_PROP_R FETCH_STATIC_PROP_IS'.split())
ASIG = PURA | set('ASSIGN ASSIGN_OBJ OP_DATA PRE_INC PRE_DEC POST_INC POST_DEC ASSIGN_OP CAST FE_RESET_R FE_FETCH_R FE_FREE'.split())
INTERNA = ASIG | set('INIT_FCALL INIT_NS_FCALL_BY_NAME INIT_FCALL_BY_NAME DO_ICALL SEND_VAL SEND_VAR SEND_VAL_EX SEND_VAR_EX FRAMELESS_ICALL_0 FRAMELESS_ICALL_1 FRAMELESS_ICALL_2 FRAMELESS_ICALL_3 CONCAT FAST_CONCAT ROPE_INIT ROPE_ADD ROPE_END INIT_ARRAY ADD_ARRAY_ELEMENT JMP_FRAMELESS'.split())
tot = sum(uso.values()); TI = sum(ins.values()); c = collections.Counter(); ci = collections.Counter(); arr = collections.Counter(); nombre = {}; bloq = collections.Counter(); vis = set(); cur = None
def cierra():
    global cur
    if not cur: return
    i, n, f, nargs, ops = cur; cur = None
    if i in vis or i not in uso: return
    vis.add(i); s = set(ops); L = len(ops)
    k = 'generador' if f & (1 << 24) else 'A pura' if s <= PURA else 'B pura + asigna' if s <= ASIG else 'C llama solo a internas' if s <= INTERNA else 'D resto'
    k += ' <=8' if L <= 8 else ' <=20' if L <= 20 else ' <=40' if L <= 40 else ' larga'; c[k] += uso[i]; ci[k] += ins[i]; nombre[i] = (k, n, L)
    if not s <= PURA and L <= 20:
        for x in s - PURA: bloq[x] += uso[i]
for l in open('/obra/web.vol'):
    if l[0] == 'F': cierra(); v = l.split(); h1, h2 = int(v[1], 16), int(v[2], 16); cur = (f'{h1 ^ rot(h2, 17):016x}', v[9], int(v[8]), int(v[6]), [])
    elif l[0] == 'O' and cur: cur[4].append(nom.get(int(l.split(' ', 2)[1]), '?'))
cierra()
print(f'{tot:,} entradas (incluye vueltas al interprete), {TI:,} instrucciones; con cuerpo encontrado {100 * sum(c.values()) / tot:.0f} %')
for k, v in sorted(c.items()): print(f'  {k:34}{100 * v / tot:6.1f} % de las entradas {100 * ci[k] / TI:6.1f} % de las instrucciones')
print('lo que impide que una funcion corta sea pura:', [(k, round(100 * v / tot, 1)) for k, v in bloq.most_common(14)])
for i, v in sorted(uso.items(), key=lambda x: -x[1])[:45]: print(f'  {100 * v / tot:5.2f} %', *nombre.get(i, ('?', i)), f'{ins[i] / v:.1f} instr')
