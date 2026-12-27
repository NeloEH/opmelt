use crate::{lee::{Fun, Lit, Nombres, Op}, registros::{registros, Puras}};
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write};

pub struct Salida { pub codigo: String, pub tabla: String, pub con_registros: bool, pub tiene_bucles: bool }
pub struct Emisor<'a> { pub f: &'a Fun, pub id: String, num: usize, nom: &'a Nombres, man: &'a BTreeMap<u32, u32>, cuenta: bool, lento: bool, pub bucles: Option<Bucles>, pub solo_bucles: bool }
/// Con --solo-bucles: a la funcion solo se entra por el principio de sus bucles y lo de fuera lo sigue haciendo PHP. `cab`: principio y final de cada bucle; `dentro`: instrucciones que caen en alguno.
pub struct Bucles { pub cab: Vec<(usize, usize)>, pub dentro: Vec<bool> }
impl Bucles {
    pub fn cabeza(&self, i: usize) -> Option<usize> { self.cab.iter().position(|b| b.0 == i) }
    /// El bucle mas corto que contiene la instruccion.
    fn de(&self, i: usize) -> Option<usize> { (0..self.cab.len()).filter(|j| self.cab[*j].0 <= i && i <= self.cab[*j].1).min_by_key(|j| self.cab[*j].1 - self.cab[*j].0) }
}

#[derive(PartialEq, Clone, Copy)]
pub enum Clase { Normal, Llama, Sale }

impl<'a> Emisor<'a> {
    pub fn nuevo(f: &'a Fun, id: usize, nom: &'a Nombres, man: &'a BTreeMap<u32, u32>, cuenta: bool, lento: bool) -> Self { Emisor { f, id: format!("{:016x}", f.h1 ^ f.h2.rotate_left(17)), num: id, nom, man, cuenta, lento, bucles: None, solo_bucles: false } }
    pub fn limita(&mut self) {
        self.solo_bucles = true;
        let n = self.f.ops.len(); let mut fin: BTreeMap<usize, usize> = BTreeMap::new(); let mut dentro = vec![false; n];
        for i in 0..n { for d in self.saltos(i) { if d <= i { let x = fin.entry(d).or_insert(i); *x = i.max(*x); for y in d..=i { dentro[y] = true } } } }
        if !fin.is_empty() { self.bucles = Some(Bucles { cab: fin.into_iter().collect(), dentro }) }
    }
    /// Quita los bucles que no lo merecen (registros::escoge). Si no queda ninguno, no cambia nada: la funcion entera se descarta despues.
    pub fn solo(&mut self, v: &[bool]) { if let Some(b) = &mut self.bucles { if b.cab.iter().any(|c| v[c.0]) { b.cab.retain(|c| v[c.0]); for (x, y) in b.dentro.iter_mut().zip(v) { *x &= *y } } } }
    pub fn n(&self, o: &Op) -> &str { self.nom.nom.get(&o.cod).map(|s| s.as_str()).unwrap_or("?") }
    pub fn clase(&self, n: &str) -> Clase {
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
        e.retain(|x| *x < f.ops.len() && self.n(&f.ops[*x]) != "OP_DATA" && self.bucles.as_ref().map_or(true, |b| b.dentro[*x] && b.de(*x).is_some()));   // una puerta en algo que no se ha convertido se llamaria a si misma sin parar
        e
    }
    pub fn emite(&self, puras: Option<&Puras>) -> Salida {
        let reg = if self.cuenta { None } else { puras.and_then(|p| registros(self, p)) };
        let (f, id) = (self.f, &self.id); let ent: Vec<usize> = self.entradas().into_iter().collect();
        let mut c = String::new();
        let _ = writeln!(c, "/* {} {} */\nFUNCION(F{id})\n{{\n\tconst zend_op *B;\n{}", f.nombre.replace("*/", ""), f.sitio.replace("*/", ""), reg.as_ref().map_or("", |r| &r.decl));
        // --cuenta: 8 contadores por funcion (ver PASO en rt.h). Las entradas en orden: las primeras, hasta pasar los RECV, son llamadas; las demas, reentradas.
        if self.cuenta {
            let pre = f.ops.iter().take_while(|o| matches!(self.n(o), "RECV" | "RECV_INIT" | "RECV_VARIADIC")).count();
            let k = ent.iter().filter(|p| **p <= pre).count();
            let _ = writeln!(c, "\tCUENTA[{b} + (e < {k} ? 0 : 2)]++;", b = self.num * 8);
        }
        if let Some(b) = &self.bucles {
            let _ = write!(c, "\tstatic cuenta_t cu[{0}]; static juicio_t ju[{0}] JUICIO;\n\tswitch (e) {{", b.cab.len());
            for (k, n) in ent.iter().enumerate() { let j = b.cabeza(*n).or_else(|| b.de(*n)).unwrap(); let _ = write!(c, " case {k}: JUZGA({j}, {}, {}); ENT({n});", self.man[&f.ops[*n].man], if b.cabeza(*n).is_some() { format!("RITMO({})", b.cab[j].1 + 1 - b.cab[j].0) } else { "0".into() }); }
        } else if self.solo_bucles {
            let ini = f.ops.iter().take_while(|o| matches!(self.n(o), "RECV" | "RECV_INIT")).count();   // por aqui pasa cada llamada, haya recibido los argumentos la que llama o las RECV
            c.push_str("\tstatic cuenta_t cu[1]; static juicio_t ju[1] JUICIO;\n\tswitch (e) {");
            for (k, n) in ent.iter().enumerate() { let _ = write!(c, " case {k}: JUZGA(0, {}, {}); ENT({n});", self.man[&f.ops[*n].man], if *n == ini { format!("RITMO({})", f.ops.len()) } else { "0".into() }); }
        } else {
            c.push_str("\tif (EXPECTED(e == 0)) ENT(0);\n\tswitch (e) {");
            for (k, n) in ent.iter().enumerate() { let _ = write!(c, " case {k}: ENT({n});"); }
        }
        c.push_str(" default: __builtin_unreachable(); }\n");
        for i in 0..f.ops.len() {
            if self.bucles.as_ref().map_or(false, |b| !b.dentro[i]) { if self.n(&f.ops[i]) != "OP_DATA" { let _ = writeln!(c, "L{i}: G{i}: opline = B + {i}; return;"); } continue }
            self.op(&mut c, i, &ent, reg.as_ref().map_or(false, |r| r.reentra.contains(&i)));
        }
        if let Some(r) = &reg { c.push_str(&r.cola); }
        c.push_str("}\n");
        for k in 0..ent.len() { let _ = writeln!(c, "PUERTA(F{id}, {id}, {k})"); }
        let mut t = String::new();
        let _ = writeln!(t, "static const uint32_t E{id}[] = {{{}}};", ent.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
        for k in 0..ent.len() { let _ = write!(t, "extern char P{id}_{k}[];"); }
        let _ = writeln!(t, "\nstatic void *const D{id}[] = {{{}}};", (0..ent.len()).map(|k| format!("P{id}_{k}")).collect::<Vec<_>>().join(","));
        Salida { codigo: c, tabla: t, con_registros: reg.is_some(), tiene_bucles: (0..f.ops.len()).any(|i| self.saltos(i).iter().any(|d| *d <= i)) }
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
    /// Lo que hace la instruccion i, sin su etiqueta.
    pub fn cuerpo(&self, i: usize) -> String { let mut c = String::new(); self.op(&mut c, i, &[], false); c.split_once("*/ ").map_or(String::new(), |x| x.1.to_string()) }
    fn op(&self, c: &mut String, i: usize, ent: &[usize], reentra: bool) {
        let o = &self.f.ops[i]; let n = self.n(o);
        if n == "OP_DATA" { return }
        let _ = write!(c, "L{i}: {}/* {n} */ ", if reentra { format!("goto R{i}; G{i}: ") } else { format!("G{i}: ") });
        let h = self.man[&o.man];
        let ini = c.len();
        if self.cuenta { let _ = write!(c, "CUENTA[{}]++; ", self.num * 8 + 1); }
        let _ = write!(c, "VEZ({}); ", o.cod);
        let mut m = "H";
        let z = if self.cuenta { format!("CUENTA[{}]++; ", self.num * 8 + 3) } else { String::new() };
        if !self.lento { if let Some(r) = self.rapido(i, o, n) { c.push_str(&r); if r.ends_with('\n') { return self.cuenta_salidas(c, ini, n) } c.push(' '); m = "HF"; } }
        match self.clase(n) {
            Clase::Sale => { let _ = writeln!(c, "{z}{m}({i}, {h}); return;"); }
            Clase::Llama if i + 1 < self.f.ops.len() => { let _ = write!(c, "if (EXPECTED(r_do_otro(B + {i}, {h}))) goto L{};", i + 1); self.sigue(c, i, ent) }
            _ => { let _ = write!(c, "{z}{m}({i}, {h});"); self.sigue(c, i, ent) }
        }
        self.cuenta_salidas(c, ini, n)
    }
    /// --cuenta: cada vuelta al interprete se cuenta como fin de la funcion (4), salida para llamar (6) u otra salida (5).
    fn cuenta_salidas(&self, c: &mut String, ini: usize, n: &str) {
        if !self.cuenta { return }
        let k = self.num * 8 + if n.starts_with("RETURN") || n == "GENERATOR_RETURN" { 4 } else if matches!(n, "DO_ICALL" | "DO_UCALL" | "DO_FCALL" | "DO_FCALL_BY_NAME" | "INCLUDE_OR_EVAL") { 6 } else { 5 };
        let t = c[ini..].replace("return;", &format!("{{ CUENTA[{k}]++; return; }}")).replace("SI_SIGUE(", &format!("SI_SIGUE_C({k}, "));
        c.truncate(ini); c.push_str(&t);
    }
}
