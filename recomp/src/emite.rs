use crate::lee::{Fun, Lit, Nombres, Op};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write};

pub struct Salida { pub codigo: String, pub tabla: String }
pub struct Emisor<'a> { pub f: &'a Fun, id: String, num: usize, nom: &'a Nombres, man: &'a BTreeMap<u32, u32>, cuenta: bool, lento: bool }

#[derive(PartialEq, Clone, Copy)]
enum Clase { Normal, Llama, Sale }

impl<'a> Emisor<'a> {
    pub fn nuevo(f: &'a Fun, id: usize, nom: &'a Nombres, man: &'a BTreeMap<u32, u32>, cuenta: bool, lento: bool) -> Self { Emisor { f, id: format!("{:016x}", f.h1 ^ f.h2.rotate_left(17)), num: id, nom, man, cuenta, lento } }
    fn n(&self, o: &Op) -> &str { self.nom.nom.get(&o.cod).map(|s| s.as_str()).unwrap_or("?") }
    fn clase(&self, n: &str) -> Clase {
        match n {
            "DO_FCALL" | "DO_ICALL" | "DO_FCALL_BY_NAME" | "INCLUDE_OR_EVAL" | "FAST_CALL" | "CALLABLE_CONVERT" => Clase::Llama,
            "DO_UCALL" | "RETURN" | "RETURN_BY_REF" | "GENERATOR_RETURN" | "GENERATOR_CREATE" | "YIELD" | "YIELD_FROM" | "FAST_RET" | "THROW" | "EXIT"
            | "HANDLE_EXCEPTION" | "USER_OPCODE" | "CALL_TRAMPOLINE" | "DISCARD_EXCEPTION" | "MATCH_ERROR" | "VERIFY_NEVER_TYPE" => Clase::Sale,
            _ => Clase::Normal,
        }
    }
    /// Destinos de salto de la instruccion i, sin contar la siguiente.
    pub fn saltos(&self, i: usize) -> Vec<usize> {
        let o = &self.f.ops[i]; let rel = |c: i64| (i as i64 + c / 32) as usize;
        match self.n(o) {
            "JMP" | "FAST_CALL" => vec![rel(o.c1)],
            "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" | "JMP_SET" | "COALESCE" | "JMP_NULL" | "FE_RESET_R" | "FE_RESET_RW" | "ASSERT_CHECK" | "BIND_INIT_STATIC_OR_JMP" | "JMP_FRAMELESS" => vec![rel(o.c2)],
            "CATCH" if o.ext & 1 == 0 => vec![rel(o.c2)],
            "FE_FETCH_R" | "FE_FETCH_RW" => vec![rel(o.ext as i32 as i64)],
            "SWITCH_LONG" | "SWITCH_STRING" | "MATCH" => {
                let mut v = vec![rel(o.ext as i32 as i64)];
                if o.t2 == 1 { if let Lit::Arr(a) = &self.f.lits[o.o2 as usize] { v.extend(a.iter().map(|x| rel(*x))) } }
                v
            }
            _ => vec![],
        }
    }
    fn entradas(&self) -> BTreeSet<usize> {
        let f = self.f; let mut e = BTreeSet::new(); e.insert(0);
        for (i, o) in f.ops.iter().enumerate() {
            let n = self.n(o);
            if matches!(n, "RECV" | "RECV_INIT") { e.insert(i); e.insert(i + 1); }
            if self.clase(n) != Clase::Normal && i + 1 < f.ops.len() { e.insert(i + 1); }
            for s in self.saltos(i) { if s <= i || matches!(n, "SWITCH_LONG" | "SWITCH_STRING" | "MATCH") { e.insert(s); } }
        }
        for t in &f.tc { for x in [t[1], t[2]] { if x != 0 { e.insert(x as usize); } } }
        e.retain(|x| *x < f.ops.len() && self.n(&f.ops[*x]) != "OP_DATA");
        e
    }
    pub fn emite(&self) -> Salida {
        let (f, id) = (self.f, &self.id); let ent: Vec<usize> = self.entradas().into_iter().collect();
        let mut c = String::new();
        let _ = writeln!(c, "/* {} {} */\nFUNCION(F{id})\n{{\n\tconst zend_op *B;", f.nombre.replace("*/", ""), f.sitio.replace("*/", ""));
        if self.cuenta { let _ = writeln!(c, "\tCUENTA[{}]++;", self.num * 2); }
        c.push_str("\tif (EXPECTED(e == 0)) ENT(0);\n\tswitch (e) {");
        for (k, n) in ent.iter().enumerate() { let _ = write!(c, " case {k}: ENT({n});"); }
        c.push_str(" default: __builtin_unreachable(); }\n");
        for i in 0..f.ops.len() { self.op(&mut c, i, &ent); }
        c.push_str("}\n");
        for k in 0..ent.len() { let _ = writeln!(c, "PUERTA(F{id}, {id}, {k})"); }
        let mut t = String::new();
        let _ = writeln!(t, "static const uint32_t E{id}[] = {{{}}};", ent.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
        for k in 0..ent.len() { let _ = write!(t, "extern char P{id}_{k}[];"); }
        let _ = writeln!(t, "\nstatic void *const D{id}[] = {{{}}};", (0..ent.len()).map(|k| format!("P{id}_{k}")).collect::<Vec<_>>().join(","));
        Salida { codigo: c, tabla: t }
    }
    /// Destinos posibles tras el manejador de Zend; cualquier otro estado vuelve al interprete.
    fn sigue(&self, c: &mut String, i: usize, ent: &[usize]) {
        let f = self.f; let o = &f.ops[i]; let ult = f.ops.len();
        let mut d = vec![];
        let sig_data = i + 1 < ult && self.n(&f.ops[i + 1]) == "OP_DATA";
        let fus = o.tr & 0x30 != 0 && i + 1 < ult && matches!(self.n(&f.ops[i + 1]), "JMPZ" | "JMPNZ");
        if sig_data { d.push(i + 2) } else if fus { d.push(i + 2); d.extend(self.saltos(i + 1)); } else { d.push(i + 1); d.extend(self.saltos(i)); if self.n(o) == "NEW" && i + 1 < ult && self.n(&f.ops[i + 1]) == "DO_FCALL" { d.push(i + 2) } }
        d.retain(|x| *x < ult); d.sort(); d.dedup();
        if d.len() > 4 { c.push_str(" switch ((uint32_t)(opline - B)) {"); for x in &d { let _ = write!(c, " case {x}: goto L{x};"); } c.push_str(" } return;\n"); let _ = ent; return }
        if matches!(self.n(o), "JMP") { d.retain(|x| self.saltos(i).contains(x)) }
        for x in &d { if *x == i + 1 && d.len() == 1 { let _ = write!(c, " SI_SIGUE({x});"); return c.push('\n') } let _ = write!(c, " SALTA_SI({x});"); }
        c.push_str(" return;\n");
    }
    fn op(&self, c: &mut String, i: usize, ent: &[usize]) {
        let o = &self.f.ops[i]; let n = self.n(o);
        if n == "OP_DATA" { return }
        let _ = write!(c, "L{i}: /* {n} */ ");
        let h = self.man[&o.man];
        if self.cuenta { let _ = write!(c, "CUENTA[{}]++; ", self.num * 2 + 1); }
        let _ = write!(c, "VEZ({}); ", o.cod);
        let mut m = "H";
        if !self.lento { if let Some(r) = self.rapido(i, o, n) { c.push_str(&r); if r.ends_with('\n') { return } c.push(' '); m = "HF"; } }
        match self.clase(n) {
            Clase::Sale => { let _ = writeln!(c, "{m}({i}, {h}); return;"); }
            Clase::Llama if i + 1 < self.f.ops.len() => { let _ = write!(c, "if (EXPECTED(r_do_otro(B + {i}, {h}))) goto L{};", i + 1); self.sigue(c, i, ent) }
            _ => { let _ = write!(c, "{m}({i}, {h});"); self.sigue(c, i, ent) }
        }
    }
}
