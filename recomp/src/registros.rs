//! Version en registros de una funcion con bucles: los numeros viven en variables de C (registros del procesador), no en la memoria de PHP, y su tipo se
//! comprueba al entrar, no en cada operacion. Si algo se sale de lo previsto (desborda, cambia de tipo, falta un indice), los valores vuelven al marco de PHP
//! y sigue la version de siempre en esa misma instruccion. Lo que aqui no se sabe hacer se hace con el codigo de siempre, con todo guardado antes.
//! El tipo de cada hueco del marco se sigue instruccion a instruccion (Est); al juntarse dos caminos con tipos distintos se pasa a uno que sirva para los dos.
use crate::{emite::{Clase, Emisor}, lee::{Fun, Lit, Op}};
use std::{cell::{Cell, RefCell}, collections::{BTreeMap, BTreeSet}, fmt::Write};

/// M en memoria, N sin definir, Z null, L entero, D decimal, B logico, C texto de un caracter, T cualquiera de los anteriores con su tipo al lado,
/// A tabla o texto en memoria con sus datos a mano, P puntero a un valor prestado (sin contar), W puntero a un valor que se va a modificar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty { M, N, Z, L, D, B, C, T, A, P, W }
use Ty::*;
/// l: el marco de PHP ya tiene este mismo valor.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Ra { t: Ty, l: bool }
type Est = Vec<Ra>;
const MEM: Ra = Ra { t: M, l: true };
struct Sal { a: usize, e: Est, pre: String }
type Paso = (String, Vec<Sal>);
const K: u32 = 1;
const CV: u32 = 8;
fn temp(t: u32) -> bool { t & 6 != 0 }
fn sl(off: i64) -> usize { (off as usize - 80) / 16 }
fn of(s: usize) -> usize { s * 16 + 80 }
#[derive(PartialEq, Clone, Copy, Debug)]
enum Pista { Num, Verd, Cont, Letra, Otro }

/// Funcion sin efectos: solo numeros propios y llamadas a otras iguales. Se llama como una funcion de C; si algo falla se abandona y PHP la repite desde el principio.
#[derive(Clone, Debug)]
pub struct Pura { pub id: String, pub par: Vec<Ty>, pub ret: Ty }
pub type Puras = BTreeMap<String, Pura>;

pub struct Reg<'a> { e: &'a Emisor<'a>, f: &'a Fun, modo: u8, pura: Option<(String, Vec<Ty>, Option<Ty>)>, puras: &'a Puras, gnum: RefCell<BTreeSet<usize>>, garr: RefCell<BTreeSet<usize>>, usa_u: Cell<bool>, usa_k: Cell<bool>, ret: Cell<Option<Ty>>, llama: RefCell<BTreeSet<(i64, String, u8)>>, ns: usize, prin: bool, usos: RefCell<BTreeMap<i64, Pista>> }

fn entero(t: Ty) -> bool { matches!(t, L | B | Z) }
fn ctipo(t: Ty) -> &'static str { match t { D => "double", T => "opn", _ => "zend_long" } }
/// Valor de C con su tipo al lado.
fn opn(t: Ty, x: &str) -> String {
    match t { T => x.into(), D => format!("KDd({x})"), L => format!("KL({x})"), B => format!("KB({x})"), C => format!("KC({x})"), _ => "KZ()".into() }
}
fn escribe(p: &str, t: Ty, x: &str) -> String {
    match t { L => format!("ZVAL_LONG({p}, {x});"), D => format!("ZVAL_DOUBLE({p}, {x});"), B => format!("ZVAL_BOOL({p}, {x});"), Z => format!("ZVAL_NULL({p});"), C => format!("ZVAL_CHAR({p}, {x});"), _ => format!("esc_t({p}, {x});") }
}
fn codigo(t: Ty, x: &str) -> String { match t { L => "4".into(), D => "5".into(), B => format!("(2 + {x})"), Z => "1".into(), C => "6".into(), _ => format!("{x}.t") } }

impl<'a> Reg<'a> {
    fn n(&self, i: usize) -> &str { self.e.n(&self.f.ops[i]) }
    fn u(&self) -> Ty { self.usa_u.set(true); match self.modo { 0 => L, 1 => D, _ => T } }
    /// Declara la variable de C `nom` con el operando. None: aqui no se puede.
    fn toma(&self, nom: &str, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<Ty> {
        if t == K {
            return Some(match &self.f.lits[idx as usize] {
                Lit::Ent(x) if *x != i64::MIN => { let _ = write!(s, "const zend_long {nom} = {x}L; "); L }
                Lit::Dec(x) => { let _ = write!(s, "const double {nom} = a_dbl({x}ull); "); D }
                Lit::Otro(1) => { let _ = write!(s, "const zend_long {nom} = 0; "); Z }
                Lit::Otro(x @ (2 | 3)) => { let _ = write!(s, "const zend_long {nom} = {}; ", x - 2); B }
                Lit::Txt(v) if v.len() == 1 => { let _ = write!(s, "const zend_long {nom} = {}; ", v[0]); C }
                _ => return None,
            });
        }
        if t == 0 { return None }
        let ty = e[sl(c)].t;
        match ty {
            L | B | C => { let _ = write!(s, "zend_long {nom} = l{c}; "); }
            D => { let _ = write!(s, "double {nom} = d{c}; "); }
            T => { let _ = write!(s, "opn {nom} = t{c}; "); }
            Z => { let _ = write!(s, "zend_long {nom} = 0; "); }
            N | W => return None,
            M | A | P => {
                if self.pura.is_some() { return None }
                if t == CV { self.gnum.borrow_mut().insert(sl(c)); }
                return Some(self.lee(nom, &Self::sitio(ty, c), self.u(), s));
            }
        }
        Some(ty)
    }
    /// Donde esta en memoria un operando que no esta en un registro.
    fn sitio(t: Ty, c: i64) -> String { if t == P { format!("p{c}") } else { format!("DER(V({c}))") } }
    /// Lee un valor de memoria suponiendo su tipo; si no es ese, @F.
    fn lee(&self, nom: &str, q: &str, u: Ty, s: &mut String) -> Ty {
        let _ = match u {
            L => write!(s, "zval *{nom}_ = {q}; if (UNEXPECTED(Z_TYPE_P({nom}_) != IS_LONG)) goto @F; zend_long {nom} = Z_LVAL_P({nom}_); "),
            D => write!(s, "zval *{nom}_ = {q}; if (UNEXPECTED(Z_TYPE_P({nom}_) != IS_DOUBLE)) goto @F; double {nom} = Z_DVAL_P({nom}_); "),
            C => write!(s, "zval *{nom}_ = {q}; if (UNEXPECTED(!una_letra({nom}_))) goto @F; zend_long {nom} = (uint8_t) Z_STRVAL_P({nom}_)[0]; "),
            _ => write!(s, "opn {nom}; if (UNEXPECTED(!lee_t({q}, &{nom})) || UNEXPECTED({nom}.t == IS_UNDEF)) goto @F; "),
        };
        u
    }
    /// Igual, pero solo enteros (claves, %, desplazamientos).
    fn ent(&self, nom: &str, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<()> {
        if t != K && t != 0 && matches!(e[sl(c)].t, M | A | P) {
            if self.pura.is_some() { return None }
            if t == CV { self.gnum.borrow_mut().insert(sl(c)); }
            if nom == "k" { self.usa_k.set(true); }
            self.lee(nom, &Self::sitio(e[sl(c)].t, c), L, s);
            return Some(());
        }
        let x = format!("{nom}_o");
        match self.toma(&x, t, idx, c, e, s)? {
            L => { let _ = write!(s, "zend_long {nom} = {x}; "); }
            T => { let _ = write!(s, "if (UNEXPECTED({x}.t != IS_LONG)) goto @F; zend_long {nom} = {x}.l; "); }
            _ => return None,
        }
        Some(())
    }
    fn pon(&self, e: &mut Est, off: i64, t: Ty, x: &str) -> String {
        e[sl(off)] = Ra { t, l: false };
        match t { L | B | C => format!("l{off} = {x}; "), D => format!("d{off} = {x}; "), T => format!("t{off} = {x}; "), _ => String::new() }
    }
    fn mata(&self, o: &Op, e: &mut Est) { if temp(o.t1) { e[sl(o.c1)] = MEM } if temp(o.t2) { e[sl(o.c2)] = MEM } }
    fn guarda(&self, s: usize, r: Ra) -> String {
        let o = of(s);
        if r.l { return String::new() }
        match r.t {
            M | A | N => String::new(),
            Z => format!("ZVAL_NULL(V({o})); "),
            P => format!("ZVAL_COPY(V({o}), p{o}); "),
            W => format!("ZVAL_INDIRECT(V({o}), p{o}); "),
            D => format!("ZVAL_DOUBLE(V({o}), d{o}); "),
            T => format!("esc_t(V({o}), t{o}); "),
            t => format!("{} ", escribe(&format!("V({o})"), t, &format!("l{o}"))),
        }
    }
    fn guarda_todo(&self, e: &Est) -> String { e.iter().enumerate().map(|(s, r)| self.guarda(s, *r)).collect() }
    fn vista(o: usize) -> String { format!("vista(DER(V({o})), &k{o}, &n{o}, &w{o}, &s{o}, &m{o}); ") }
    fn vistas(&self, e: &Est) -> String { e.iter().enumerate().filter(|(_, r)| r.t == A).map(|(s, _)| Self::vista(of(s))).collect() }
    /// Del marco a su registro, comprobando el tipo.
    fn carga(&self, s: usize, t: Ty, falla: &str) -> String {
        let o = of(s);
        match t {
            L => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_LONG)) goto {falla}; l{o} = Z_LVAL_P(V({o})); "),
            D => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_DOUBLE)) goto {falla}; d{o} = Z_DVAL_P(V({o})); "),
            B => format!("if (UNEXPECTED((Z_TYPE_P(V({o})) | 1) != IS_TRUE)) goto {falla}; l{o} = Z_TYPE_P(V({o})) == IS_TRUE; "),
            N => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_UNDEF)) goto {falla}; "),
            Z => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_NULL)) goto {falla}; "),
            C => format!("if (UNEXPECTED(!una_letra(V({o})))) goto {falla}; l{o} = (uint8_t) Z_STRVAL_P(V({o}))[0]; "),
            T => format!("if (UNEXPECTED(!lee_t(V({o}), &t{o}))) goto {falla}; "),
            A => Self::vista(o),
            _ => String::new(),
        }
    }
    fn une(a: Ra, b: Ra) -> Ra {
        if a.t == b.t { return Ra { t: a.t, l: a.l && b.l } }
        if a.t == A || b.t == A { return Ra { t: A, l: true } }
        let esc = |t| matches!(t, N | Z | L | D | B | C | T);
        if esc(a.t) && esc(b.t) { return Ra { t: T, l: a.l && b.l } }
        MEM
    }
    fn conv(&self, de: &Est, a: &Est) -> String {
        let mut c = String::new();
        for s in 0..de.len() {
            let (x, y) = (de[s], a[s]); let o = of(s);
            if x.t == y.t { continue }
            match y.t {
                T => { let v = match x.t { D => format!("d{o}"), N => { let _ = write!(c, "t{o} = KN(); "); continue } _ => format!("l{o}") }; let _ = write!(c, "t{o} = {}; ", opn(x.t, &v)); }
                A => { c.push_str(&self.guarda(s, x)); c.push_str(&Self::vista(o)); }
                _ if self.pura.is_some() => {}   // no tiene marco propio: lo que no esta en un registro es que ya no hace falta
                _ => c.push_str(&self.guarda(s, x)),
            }
        }
        c
    }
    /// Para que se usara el temporal que va a dejar la instruccion i.
    fn pista(&self, off: i64, i: usize) -> Pista {
        for k in i + 1..self.f.ops.len() {
            let o = &self.f.ops[k]; let (u1, u2) = (temp(o.t1) && o.c1 == off, temp(o.t2) && o.c2 == off);
            if u1 || u2 { return self.uso(k, u1) }
        }
        Pista::Otro
    }
    fn uso(&self, k: usize, u1: bool) -> Pista {
        let o = &self.f.ops[k]; let n = self.n(k);
        let sig = |x: &Op| if x.tr & 8 != 0 { self.uso_cv(x.res as i64) } else { self.pista(x.res as i64, k) };
        match n {
            "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "POW" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT" | "IS_SMALLER" | "IS_SMALLER_OR_EQUAL" | "SPACESHIP" | "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" => Pista::Num,
            "CAST" if o.ext == 4 || o.ext == 5 => Pista::Num,
            "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" | "BOOL" | "BOOL_NOT" => Pista::Verd,
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "ISSET_ISEMPTY_DIM_OBJ" | "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" if !u1 => if self.modo == 4 { Pista::Cont } else { Pista::Num },
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_LIST_R" => if (self.clave_ent(o) || self.clave_txt(o)) && sig(o) != Pista::Otro { Pista::Cont } else { Pista::Otro },
            "ISSET_ISEMPTY_DIM_OBJ" => if self.clave_ent(o) || self.clave_txt(o) { Pista::Cont } else { Pista::Otro },
            "COUNT" => Pista::Cont,
            "IS_IDENTICAL" | "IS_NOT_IDENTICAL" | "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE" | "CASE_STRICT" => {
                let (t, x, c) = if u1 { (o.t2, o.o2, o.c2) } else { (o.t1, o.o1, o.c1) };
                if t == K { return self.pista_lit(x) }
                if t == CV { return match self.uso_cv(c) { Pista::Letra => Pista::Letra, Pista::Num => Pista::Num, _ => Pista::Otro } }
                // Dos temporales: letras si alguno sale de un texto.
                let texto = |t: u32, c: i64| temp(t) && (0..k).rev().find(|j| temp(self.f.ops[*j].tr) && self.f.ops[*j].res as i64 == c).map_or(false, |j| self.n(j) == "FETCH_DIM_R" && self.f.ops[j].t1 == CV && self.es_texto(self.f.ops[j].c1));
                if texto(o.t1, o.c1) || texto(o.t2, o.c2) { Pista::Letra } else { Pista::Num }
            }
            "CONCAT" | "FAST_CONCAT" => Pista::Cont,
            "ASSIGN_OP" if !u1 && o.ext == 8 => Pista::Cont,
            "QM_ASSIGN" | "COALESCE" => sig(o),
            "ASSIGN" if !u1 => { let p = self.uso_cv(o.c1); if p == Pista::Otro { Pista::Cont } else { p } }
            "ASSIGN_OP" if !u1 => Pista::Num,
            "OP_DATA" => { let q = &self.f.ops[k - 1]; if self.n(k - 1) == "ASSIGN_DIM" && q.t2 != 0 && !self.clave_ent(q) { Pista::Otro } else { Pista::Num } }
            "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "SEND_VAR_EX" => {
                let mut p = 0;
                for j in (0..k).rev() {
                    let m = self.n(j);
                    if m.starts_with("DO_") { p += 1 }
                    else if m.starts_with("INIT_") && m.contains("CALL") {
                        if p == 0 { return match self.nombre(j).as_ref().map(|x| if self.puras.contains_key(&x.0) { x.0.as_str() } else { x.1.as_str() }) { Some("ord") => Pista::Letra, Some(x) if intrinseca(x) || self.puras.contains_key(x) => Pista::Num, _ => Pista::Otro } }
                        p -= 1
                    }
                }
                Pista::Otro
            }
            "FRAMELESS_ICALL_2" => if self.f.sin_marco.contains_key(&k) { Pista::Num } else { Pista::Otro },
            _ => Pista::Otro,
        }
    }
    fn pista_lit(&self, x: i64) -> Pista { match &self.f.lits[x as usize] { Lit::Txt(v) => if v.len() == 1 { Pista::Letra } else { Pista::Otro }, Lit::Ent(_) | Lit::Dec(_) => Pista::Num, Lit::Otro(1..=3) => Pista::Verd, _ => Pista::Otro } }
    /// La clave de esta lectura o escritura puede ser un entero.
    fn clave_ent(&self, o: &Op) -> bool { if o.t2 == K { matches!(self.f.lits[o.o2 as usize], Lit::Ent(_)) } else { o.t2 != 0 } }
    /// La clave es un texto fijo: $x['precio'].
    fn clave_txt(&self, o: &Op) -> bool { o.t2 == K && matches!(self.f.lits[o.o2 as usize], Lit::Txt(_)) }
    /// Una clave que no es un numero en un registro: un texto fijo («s») o, en el modo 4, lo que haya en memoria, entero o texto («z»). Da el final del nombre de la rutina y la clave.
    fn clave(&self, i: usize, o: &Op, e: &Est, c: &mut String) -> Option<(char, String)> {
        if self.clave_txt(o) { return Some(('s', format!("K({i},{})", o.c2))) }
        if self.modo != 4 || o.t2 == K || o.t2 == 0 || !matches!(e[sl(o.c2)].t, M | A | P) { return None }
        let _ = write!(c, "zval *kz = {}; if (UNEXPECTED(Z_TYPE_P(kz) != IS_LONG) && UNEXPECTED(Z_TYPE_P(kz) != IS_STRING)) goto @S; ", Self::sitio(e[sl(o.c2)].t, o.c2)); Some(('z', "kz".into()))
    }
    /// La clave era un temporal en memoria: ya se ha usado.
    fn suelta_clave(&self, o: &Op, e: &Est, k: &Option<(char, String)>) -> String { if matches!(k, Some(('z', _))) && temp(o.t2) && e[sl(o.c2)].t == M { format!("zval_ptr_dtor_nogc(V({})); ", o.c2) } else { String::new() } }
    /// Declara q, puntero al elemento. En una variable no hace falta vista: se va a la tabla.
    fn elem_txt(&self, k: &(char, String), o: &Op, e: &Est) -> Option<String> { let t = e[sl(o.c1)].t; if !(t == P || (matches!(t, M | A) && o.t1 == CV)) { return None } Some(format!("zval *q = r_elem_{}({}, {}); ", k.0, Self::sitio(t, o.c1), k.1)) }
    /// Declara q, puntero a una propiedad estatica que PHP ya encontro (NULL si no). `static::` no: su clase cambia de una llamada a otra.
    fn estatica(&self, i: usize, o: &Op, ca: u32) -> Option<String> {
        if o.t1 != K || (o.t2 != K && o.t2 != 0) { return None }
        Some(format!("zval *q = {}CACHE({ca} + 8); ", if o.t2 == K { String::new() } else { format!("(B[{i}].op2.num & 15) == ZEND_FETCH_CLASS_STATIC ? NULL : (zval *) ") }))
    }
    /// Declara `nom`, el trozo de texto que hay en un operando: un texto, un entero o una letra.
    fn trozo(&self, i: usize, nom: &str, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<()> {
        if t == K { if !matches!(self.f.lits[idx as usize], Lit::Txt(_)) { return None } let _ = write!(s, "tro {nom}; tro_z(&{nom}, K({i},{c})); "); return Some(()) }
        let ty = e[sl(c)].t;
        let _ = match ty {
            M | A | P => write!(s, "tro {nom}; if (UNEXPECTED(!tro_z(&{nom}, {}))) goto @S; ", Self::sitio(ty, c)),
            L => write!(s, "tro {nom}; tro_l(&{nom}, l{c}); "), C => write!(s, "tro {nom}; tro_c(&{nom}, l{c}); "),
            T => write!(s, "tro {nom}; if (t{c}.t == IS_LONG) tro_l(&{nom}, t{c}.l); else if (t{c}.t == UNA) tro_c(&{nom}, t{c}.l); else goto @S; "),
            _ => return None,
        };
        Some(())
    }
    /// La variable se pasa a strlen(): casi seguro es un texto.
    fn es_texto(&self, off: i64) -> bool { (0..self.f.ops.len()).any(|j| self.n(j) == "STRLEN" && self.f.ops[j].t1 == CV && self.f.ops[j].c1 == off) }
    fn uso_cv(&self, off: i64) -> Pista {
        if let Some(p) = self.usos.borrow().get(&off) { return *p }
        self.usos.borrow_mut().insert(off, Pista::Otro);   // variables que se copian en circulo
        let p = self.busca_uso(off); self.usos.borrow_mut().insert(off, p); p
    }
    fn busca_uso(&self, off: i64) -> Pista {
        let mut p = Pista::Otro;
        for (k, o) in self.f.ops.iter().enumerate() {
            let n = self.n(k); let (u1, u2) = (o.t1 == CV && o.c1 == off, o.t2 == CV && o.c2 == off);
            if (!u1 && !u2) || matches!(n, "ASSIGN" | "FE_FETCH_R" | "RETURN" | "ECHO") { continue }
            if u1 && (n.starts_with("FETCH_DIM") || n.starts_with("ASSIGN_DIM") || n.starts_with("FETCH_OBJ") || n.starts_with("ASSIGN_OBJ") || matches!(n, "INIT_METHOD_CALL" | "FE_RESET_R" | "COUNT" | "STRLEN")) { return Pista::Cont }
            let q = match n {
                "IS_IDENTICAL" | "IS_NOT_IDENTICAL" | "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE" | "CASE_STRICT" => { let (t, x) = if u1 { (o.t2, o.o2) } else { (o.t1, o.o1) }; if t == K { self.pista_lit(x) } else { Pista::Otro } }
                "ASSIGN_OP" => if o.ext != 8 { Pista::Num } else { Pista::Otro },
                "OP_DATA" => Pista::Num,
                _ => self.uso(k, u1),
            };
            if q == Pista::Letra { return q }
            if q == Pista::Num { p = q }
        }
        p
    }
    /// Nombre de la funcion que se llama y, dentro de un espacio de nombres, el de la global que se usa si esa no existe.
    fn nombre(&self, i: usize) -> Option<(String, String)> {
        let o = &self.f.ops[i]; let t = |k: i64| match self.f.lits.get(k as usize) { Some(Lit::Txt(v)) => Some(String::from_utf8_lossy(v).to_lowercase()), _ => None };
        let d = match self.n(i) {
            "INIT_FCALL" | "INIT_FCALL_BY_NAME" => 0, "INIT_NS_FCALL_BY_NAME" => 2,
            // Un metodo: el de la propia clase o la que se nombra; si no, el unico que se llame asi. Es una apuesta: antes de llamar se comprueba que es el que encontro PHP.
            "INIT_METHOD_CALL" | "INIT_STATIC_METHOD_CALL" if o.t2 == K => {
                let m = t(o.o2)?; let cl = if o.t1 == K { if self.n(i) == "INIT_METHOD_CALL" { return None } t(o.o1)? } else { if o.t1 == 0 && self.n(i) != "INIT_METHOD_CALL" && o.c1 & 15 != 1 { return None } self.f.nombre.split("::").next()?.to_lowercase() };
                let k = format!("{cl}::{m}"); let unico = format!("::{m}"); let k = if !self.puras.contains_key(&k) && !self.puras.contains_key(&format!("{k}#d")) && self.f.nombre.to_lowercase() != k { unico } else { k };
                return Some((k, String::new()));
            }
            _ => return None,
        };
        Some((t(o.o2)?, t(o.o2 + d)?))
    }

    /// Operacion sobre a y b ya declaradas: (tipo, preparacion, expresion).
    fn arit(&self, n: &str, ta: Ty, tb: Ty) -> Option<(Ty, String, String)> {
        let ok = |t| entero(t) || matches!(t, D | T);
        if !ok(ta) || !ok(tb) { return None }
        // Dos enteros, tambien si vienen con su tipo al lado.
        let ent2 = || -> Option<(String, &str, &str)> {
            if ta == D || tb == D { return None }
            let mut p = String::new();
            for (t, v) in [(ta, "a"), (tb, "b")] { if t == T { let _ = write!(p, "if (UNEXPECTED({v}.t != IS_LONG)) goto @F; "); } }
            Some((p, if ta == T { "a.l" } else { "a" }, if tb == T { "b.l" } else { "b" }))
        };
        let dec = |t: Ty, v: &str| if t == T { format!("DE({v})") } else { format!("(double) {v}") };
        let num = || -> String { [(ta, "a"), (tb, "b")].iter().filter(|x| x.0 == T).map(|x| format!("if (UNEXPECTED(!NUMERO({}))) goto @F; ", x.1)).collect() };
        let junto = |t: Ty, v: &str| opn(if t == T { T } else { L }, v);
        match n {
            "ADD" | "SUB" | "MUL" => {
                let (f, c) = match n { "ADD" => ("add", "+"), "SUB" => ("sub", "-"), _ => ("mul", "*") };
                if entero(ta) && entero(tb) {
                    if self.modo < 3 { return Some((L, format!("zend_long z; if (UNEXPECTED(__builtin_s{f}l_overflow(a, b, &z))) goto @O; "), "z".into())) }
                    return Some((T, format!("zend_long z; opn r; if (UNEXPECTED(__builtin_s{f}l_overflow(a, b, &z))) r = KDd((double) a {c} (double) b); else r = KL(z); "), "r".into()));
                }
                if ta == D || tb == D { return Some((D, num(), format!("{} {c} {}", dec(ta, "a"), dec(tb, "b")))) }
                Some((T, format!("opn r; if (UNEXPECTED(!t_{f}({}, {}, &r))) goto @F; ", junto(ta, "a"), junto(tb, "b")), "r".into()))
            }
            "MOD" => { let (p, a, b) = ent2()?; Some((L, format!("{p}if (UNEXPECTED((zend_ulong) {b} + 1 <= 1)) goto @S; "), format!("resto({a}, {b})"))) }
            "SL" | "SR" => { let (p, a, b) = ent2()?; Some((L, format!("{p}if (UNEXPECTED((zend_ulong) {b} >= 64)) goto @S; "), if n == "SL" { format!("(zend_long) ((zend_ulong) {a} << {b})") } else { format!("{a} >> {b}") })) }
            "BW_AND" | "BW_OR" | "BW_XOR" => { let (p, a, b) = ent2()?; Some((L, p, format!("{a} {} {b}", match n { "BW_AND" => "&", "BW_OR" => "|", _ => "^" }))) }
            "DIV" => {
                if ta == D || tb == D { return Some((D, format!("{}double y = {}; if (UNEXPECTED(y == 0)) goto @S; ", num(), dec(tb, "b")), format!("{} / y", dec(ta, "a")))) }
                Some((T, format!("opn r; if (UNEXPECTED(!t_div({}, {}, &r))) goto @F; ", junto(ta, "a"), junto(tb, "b")), "r".into()))
            }
            "POW" if ta == D || tb == D => Some((D, num(), format!("pow({}, {})", dec(ta, "a"), dec(tb, "b")))),
            _ => None,
        }
    }
    fn verdad(&self, t: Ty) -> Option<(String, String)> {
        Some(match t {
            L => (String::new(), "a != 0".into()),
            D => ("if (UNEXPECTED(a != a)) goto @F; ".into(), "a != 0".into()),
            B => (String::new(), "a".into()),
            Z => (String::new(), "0".into()),
            C => (String::new(), "a != '0'".into()),
            T => ("int q = t_verdad(a); if (UNEXPECTED(q < 0)) goto @F; ".into(), "q".into()),
            _ => return None,
        })
    }
    /// Un resultado logico: a su hueco, o salta si va unido al JMPZ/JMPNZ siguiente.
    fn cond(&self, i: usize, o: &Op, mut e: Est, pre: String, x: &str) -> Paso {
        if o.tr & 0x30 != 0 {
            let d = self.e.saltos(i + 1)[0]; let (si, no) = if o.tr & 0x10 != 0 { (i + 2, d) } else { (d, i + 2) };
            return (format!("{}{pre}if ({x}) goto @0; goto @1;", if d <= i { "if (INTERRUMPE()) goto @S; " } else { "" }), vec![Sal { a: si, e: e.clone(), pre: String::new() }, Sal { a: no, e, pre: String::new() }]);
        }
        let p = self.pon(&mut e, o.res as i64, B, &format!("({x}) != 0"));
        self.sigue(i + 1, format!("{pre}{p}"), e)
    }
    /// isset() o empty() de lo que hay en q, que existe.
    fn vacio(&self, i: usize, o: &Op, e: Est, mut c: String) -> Paso {
        if o.ext & 1 == 0 { return self.cond(i, o, e, c, "Z_TYPE_P(DER(q)) > IS_NULL") }
        c.push_str("q = DER(q); if (UNEXPECTED(Z_TYPE_P(q) == IS_OBJECT) || (Z_TYPE_P(q) == IS_DOUBLE && UNEXPECTED(Z_DVAL_P(q) != Z_DVAL_P(q)))) goto @S; "); self.cond(i, o, e, c, "Z_TYPE_P(q) == IS_LONG ? !Z_LVAL_P(q) : !zend_is_true(q)")
    }
    fn sigue(&self, a: usize, c: String, e: Est) -> Paso { (format!("{c}goto @0;"), vec![Sal { a, e, pre: String::new() }]) }
    /// Declara q, puntero al elemento k de lo que hay en el operando contenedor (NULL si no esta).
    fn elem(&self, t1: u32, c1: i64, e: &Est) -> Option<String> {
        match e[sl(c1)].t {
            A if t1 == CV => Some(format!("zval *q = EXPECTED((zend_ulong) k < n{c1}) ? k{c1} + k : r_elem(V({c1}), k); if (q && UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF)) q = NULL; ")),
            P => Some(format!("zval *q = elem(p{c1}, k); ")),
            M if t1 == CV => { self.garr.borrow_mut().insert(sl(c1)); None }
            _ => None,
        }
    }
    fn hay_punteros(&self, e: &Est, menos: i64) -> bool { e.iter().enumerate().any(|(s, r)| matches!(r.t, P | W) && of(s) as i64 != menos) }
    /// Declara q, puntero al elemento k que se va a cambiar (con la tabla ya propia).
    fn elem_w(&self, i: usize, o: &Op, e: &Est) -> Option<String> {
        match e[sl(o.c1)].t {
            A if o.t1 == CV => Some(format!("zval *q; if (EXPECTED((zend_ulong) k < w{0})) q = k{0} + k; else {{ X->opline = B + {i}; q = r_elem_w(DER(V({0})), k); {1}}} if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF) || UNEXPECTED(Z_ISREF_P(q))) goto @S; ", o.c1, self.vistas(e))),
            W => Some(format!("X->opline = B + {i}; zval *q = r_elem_w(p{}, k); if (UNEXPECTED(!q)) goto @S; ", o.c1)),
            M if o.t1 == CV => { self.garr.borrow_mut().insert(sl(o.c1)); None }
            _ => None,
        }
    }
    fn elem_ws(&self, i: usize, k: &(char, String), o: &Op, e: &Est) -> Option<String> {
        let t = e[sl(o.c1)].t; let z = match t { W => format!("p{}", o.c1), M | A if o.t1 == CV => format!("DER(V({}))", o.c1), _ => return None };
        Some(format!("X->opline = B + {i}; zval *q = r_elem_w{}({z}, {}); {}if (UNEXPECTED(!q)) goto @S; ", k.0, k.1, self.vistas(e)))
    }
    fn objeto(&self, o: &Op, e: &Est) -> Option<String> { match o.t1 { 0 => Some("Z_OBJ(X->This)".into()), CV if e[sl(o.c1)].t == M => Some(format!("obj_de(V({}))", o.c1)), _ => None } }

    /// La instruccion i en registros, o None.
    fn nativo(&self, i: usize, e0: &Est) -> Option<Paso> {
        let o = &self.f.ops[i]; let n = self.n(i); let mut e = e0.clone(); let mut c = String::new(); let res = o.tr & 14 != 0; let r = o.res as i64; let mem = self.pura.is_none();
        if i + 1 >= self.f.ops.len() && n != "RETURN" { return None }
        let (ta, tb);
        match n {
            "NOP" => return Some(self.sigue(i + 1, c, e)),
            "JMP" => { let d = self.e.saltos(i)[0]; if d <= i { c.push_str("if (INTERRUMPE()) goto @S; "); } return Some(self.sigue(d, c, e)) }
            "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" => {
                if o.t1 == K || matches!(e[sl(o.c1)].t, M | A | P) { return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; let (p, x) = self.verdad(ta)?; self.mata(o, &mut e);
                let d = self.e.saltos(i)[0]; let (si, no) = if n.starts_with("JMPZ") { (i + 1, d) } else { (d, i + 1) };
                if d <= i { c.push_str("if (INTERRUMPE()) goto @S; "); }
                c.push_str(&p);
                if n.ends_with("EX") { let q = self.pon(&mut e, r, B, &format!("({x}) != 0")); c.push_str(&q); let _ = write!(c, "if (l{r}) goto @0; goto @1;"); } else { let _ = write!(c, "if ({x}) goto @0; goto @1;"); }
                return Some((c, vec![Sal { a: si, e: e.clone(), pre: String::new() }, Sal { a: no, e, pre: String::new() }]));
            }
            "BOOL" | "BOOL_NOT" => {
                if o.t1 == K || matches!(e[sl(o.c1)].t, M | A | P) { return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; let (p, x) = self.verdad(ta)?; c.push_str(&p); self.mata(o, &mut e);
                let q = self.pon(&mut e, r, B, &if n == "BOOL" { format!("({x}) != 0") } else { format!("!({x})") }); c.push_str(&q);
            }
            "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "POW" => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                let (t, p, x) = self.arit(n, ta, tb)?; self.mata(o, &mut e); c.push_str(&p); let q = self.pon(&mut e, r, t, &x); c.push_str(&q);
            }
            "BW_NOT" => { self.ent("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e); let q = self.pon(&mut e, r, L, "~a"); c.push_str(&q); }
            "CAST" if o.ext == 4 || o.ext == 5 => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e);
                let (t, x) = if o.ext == 5 {
                    match ta { L | B | Z => (D, "(double) a"), D => (D, "a"), T => { c.push_str("if (UNEXPECTED(!NUMERO(a))) goto @F; "); (D, "DE(a)") } _ => return None }
                } else {
                    match ta {
                        L | B | Z => (L, "a"), C => (L, "a >= '0' && a <= '9' ? a - '0' : 0"),
                        D => { c.push_str("if (UNEXPECTED(a != a) || UNEXPECTED(!ZEND_DOUBLE_FITS_LONG(a))) goto @S; "); (L, "(zend_long) a") }
                        T => { c.push_str("if (UNEXPECTED(!NUMERO(a)) || UNEXPECTED(a.t == IS_DOUBLE && (DBL(a) != DBL(a) || !ZEND_DOUBLE_FITS_LONG(DBL(a))))) goto @F; "); (L, "a.t == IS_LONG ? a.l : (zend_long) DBL(a)") }
                        _ => return None,
                    }
                };
                let q = self.pon(&mut e, r, t, x); c.push_str(&q);
            }
            "IS_SMALLER" | "IS_SMALLER_OR_EQUAL" => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?; self.mata(o, &mut e);
                let op = if n == "IS_SMALLER" { "<" } else { "<=" };
                let x = match (ta, tb) {
                    (L, L) | (C, C) => format!("a {op} b"),
                    (L | D, L | D) => format!("(double) a {op} (double) b"),
                    (T, L | D | T) | (L | D, T) => { let _ = write!(c, "int q = c_menor({}, {}, {}); if (UNEXPECTED(q < 0)) goto @F; ", opn(ta, "a"), opn(tb, "b"), (n != "IS_SMALLER") as u8); "q".into() }
                    _ => return None,
                };
                return Some(self.cond(i, o, e, c, &x));
            }
            "SPACESHIP" => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?; self.mata(o, &mut e);
                let x = match (ta, tb) { (L, L) => "a < b ? -1 : a > b", (L | D, L | D) => "(double) a == (double) b ? 0 : (double) a < (double) b ? -1 : 1", _ => return None };
                let q = self.pon(&mut e, r, L, x); c.push_str(&q);
            }
            "IS_IDENTICAL" | "IS_NOT_IDENTICAL" | "CASE_STRICT" | "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE" => {
                let estricto = !matches!(n, "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE"); let no = n.contains("_NOT_");
                for (t, x, t2, c2) in [(o.t1, o.o1, o.t2, o.c2), (o.t2, o.o2, o.t1, o.c1)] {
                    if t != K || t2 == K { continue }
                    // Con null, true, false o un texto, lo que hay en memoria no tiene por que ser un numero.
                    if matches!(e[sl(c2)].t, M | A | P) && !matches!(self.f.lits[x as usize], Lit::Ent(_) | Lit::Dec(_)) { return None }
                    if let (C, Lit::Txt(v), true) = (e[sl(c2)].t, &self.f.lits[x as usize], estricto) { if v.len() != 1 { if n != "CASE_STRICT" { self.mata(o, &mut e); } return Some(self.cond(i, o, e, c, if no { "1" } else { "0" })) } }
                }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if !n.starts_with("CASE") { self.mata(o, &mut e); }
                let x: String = if estricto {
                    if ta == T || tb == T { let _ = write!(c, "int q = t_ident({}, {}); if (UNEXPECTED(q < 0)) goto @F; ", opn(ta, "a"), opn(tb, "b")); "q".into() }
                    else if ta != tb { "0".into() } else if ta == Z { "1".into() } else { "a == b".into() }
                } else {
                    match (ta, tb) {
                        (L, L) | (C, C) | (B, B) => "a == b".into(), (L | D, L | D) => "(double) a == (double) b".into(),
                        (T, T | L | D) | (L | D, T) => { let _ = write!(c, "int q = t_igual({}, {}); if (UNEXPECTED(q < 0)) goto @F; ", opn(ta, "a"), opn(tb, "b")); "q".into() }
                        _ => return None,
                    }
                };
                return Some(self.cond(i, o, e, c, &if no { format!("!({x})") } else { x }));
            }
            "TYPE_CHECK" => {
                if o.t1 == K || matches!(e[sl(o.c1)].t, M | A | P | N) { return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e);
                if ta == T { c.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                let x = format!("({}u >> {}) & 1", o.ext, codigo(ta, "a")); return Some(self.cond(i, o, e, c, &x));
            }
            "ISSET_ISEMPTY_CV" if o.ext & 1 == 0 => { let x = match e[sl(o.c1)].t { N | Z => "0".into(), L | D | B | C => "1".into(), T => format!("t{}.t > IS_NULL", o.c1), _ => return None }; return Some(self.cond(i, o, e, c, &x)) }
            "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" => {
                let (op, lim, f) = if n.ends_with("INC") { ("+", "ZEND_LONG_MAX", "add") } else { ("-", "ZEND_LONG_MIN", "sub") }; let pre = n.starts_with("PRE");
                if o.t1 != CV {
                    if e[sl(o.c1)].t != W { return None }
                    ta = self.lee("a", &format!("p{}", o.c1), self.u(), &mut c); self.mata(o, &mut e);
                    let x = match ta {
                        L => { let _ = write!(c, "if (UNEXPECTED(a == {lim})) goto @O; ZVAL_LONG(a_, a {op} 1); "); format!("a {op} 1") }
                        D => { let _ = write!(c, "ZVAL_DOUBLE(a_, a {op} 1.0); "); format!("a {op} 1.0") }
                        _ => { let _ = write!(c, "opn z; if (UNEXPECTED(!t_{f}(a, KL(1), &z))) goto @F; esc_t(p{}, z); ", o.c1); "z".into() }
                    };
                    if res { let q = self.pon(&mut e, r, ta, if pre { &x } else { "a" }); c.push_str(&q); }
                    return Some(self.sigue(i + 1, c, e));
                }
                let v = o.c1; let t = e[sl(v)].t;
                if matches!(t, M | A) { self.gnum.borrow_mut().insert(sl(v)); return None }
                let (nt, x) = match t {
                    L if self.modo < 3 => { let _ = write!(c, "zend_long a = l{v}; if (UNEXPECTED(a == {lim})) goto @O; "); (L, format!("a {op} 1")) }
                    L => { let _ = write!(c, "zend_long a = l{v}; opn z; t_{f}(KL(a), KL(1), &z); "); (T, "z".into()) }
                    D => { let _ = write!(c, "double a = d{v}; "); (D, format!("a {op} 1.0")) }
                    T => { let _ = write!(c, "opn a = t{v}, z; if (UNEXPECTED(!t_{f}(a, KL(1), &z))) goto @F; "); (T, "z".into()) }
                    _ => return None,
                };
                let p = self.pon(&mut e, v, nt, &x); c.push_str(&p);
                if res { let q = self.pon(&mut e, r, if pre { nt } else { t }, if pre { &x } else { "a" }); c.push_str(&q); }
            }
            "ASSIGN" if o.t1 == CV => {
                if !res && mem && temp(o.t2) && e[sl(o.c2)].t == P {
                    let v = o.c1; let vis = e[sl(v)].t == A; let _ = write!(c, "if (UNEXPECTED(!r_asig_p(V({v}), p{}))) goto @S; {}", o.c2, if vis { Self::vista(v as usize) } else { String::new() });
                    self.mata(o, &mut e); if !vis { e[sl(v)] = MEM; } return Some(self.sigue(i + 1, c, e));
                }
                if o.t2 != K && matches!(e[sl(o.c2)].t, M | A | P | N | W) {
                    if o.t2 == CV && e[sl(o.c2)].t == M && self.gnum.borrow().contains(&sl(o.c1)) { self.gnum.borrow_mut().insert(sl(o.c2)); }
                    return None;
                }
                tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if tb == T { c.push_str("if (UNEXPECTED(b.t == IS_UNDEF)) goto @F; "); }
                if matches!(e[sl(o.c1)].t, M | A) { if !mem { return None } let _ = write!(c, "if (UNEXPECTED(Z_REFCOUNTED_P(V({})))) goto @S; ", o.c1); }
                self.mata(o, &mut e); let p = self.pon(&mut e, o.c1, tb, "b"); c.push_str(&p);
                if res { let q = self.pon(&mut e, r, tb, "b"); c.push_str(&q); }
            }
            "QM_ASSIGN" | "COPY_TMP" => {
                if o.t1 != K && matches!(e[sl(o.c1)].t, M | A | P | N | W) { return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?;
                if ta == T && o.t1 == CV { c.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                if n == "QM_ASSIGN" { self.mata(o, &mut e); }
                let q = self.pon(&mut e, r, ta, "a"); c.push_str(&q);
            }
            "ASSIGN_OP" if o.t1 == CV && o.ext == 8 && !res && mem && matches!(e[sl(o.c1)].t, M | A) => {
                self.trozo(i, "b", o.t2, o.o2, o.c2, &e, &mut c)?; let su = if temp(o.t2) && e[sl(o.c2)].t == M { format!("zval_ptr_dtor_nogc(V({})); ", o.c2) } else { String::new() }; self.mata(o, &mut e);
                let _ = write!(c, "X->opline = B + {i}; if (UNEXPECTED(!r_pega(DER(V({})), b.p, b.n))) goto @S; {su}{}", o.c1, self.vistas(&e));
            }
            "CONCAT" | "FAST_CONCAT" if o.tr & 6 != 0 && mem => {
                self.trozo(i, "a", o.t1, o.o1, o.c1, &e, &mut c)?; self.trozo(i, "b", o.t2, o.o2, o.c2, &e, &mut c)?;
                let en = |t: u32, k: i64| if temp(t) && e[sl(k)].t == M { format!("V({k})") } else { "NULL".into() };
                let _ = write!(c, "X->opline = B + {i}; if (UNEXPECTED(!r_une(V({r}), {}, {}, &a, &b))) goto @S; ", en(o.t1, o.c1), en(o.t2, o.c2)); self.mata(o, &mut e); e[sl(r)] = MEM;
            }
            "ASSIGN_OP" if o.t1 == CV => {
                let m = oper(o.ext)?; let v = o.c1; let memoria = matches!(e[sl(v)].t, M | A);
                if memoria { self.gnum.borrow_mut().insert(sl(v)); }
                tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if memoria { return None }
                ta = self.toma("a", CV, 0, v, &e, &mut c)?;
                let (t, p, x) = self.arit(m, ta, tb)?; self.mata(o, &mut e); let _ = write!(c, "{p}{} y_ = {x}; ", ctipo(t));
                let q = self.pon(&mut e, v, t, "y_"); c.push_str(&q);
                if res { let q = self.pon(&mut e, r, t, "y_"); c.push_str(&q); }
            }
            "FREE" => { if matches!(e[sl(o.c1)].t, M | W) { return None } self.mata(o, &mut e); }
            "COALESCE" if o.t1 != K => {
                let d = self.e.saltos(i)[0]; let t = e[sl(o.c1)].t; self.mata(o, &mut e); let mut f = e.clone();
                match t { Z | N => return Some(self.sigue(i + 1, c, e)), L | D | B | C | T => {} _ => return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, e0, &mut c)?; let q = self.pon(&mut f, r, ta, "a");
                if ta == T { c.push_str("if (a.t <= IS_NULL) goto @1; "); }
                let _ = write!(c, "{q}goto @0;");
                return Some((c, vec![Sal { a: d, e: f, pre: String::new() }, Sal { a: i + 1, e, pre: String::new() }]));
            }
            "STRLEN" | "COUNT" if o.t1 != K && mem => {
                let t1 = e[sl(o.c1)].t; if !(t1 == P || (matches!(t1, M | A) && o.t1 == CV)) { return None }
                let (t, x) = if n == "STRLEN" { ("IS_STRING", "Z_STRLEN_P(q)") } else { ("IS_ARRAY", "zend_hash_num_elements(Z_ARRVAL_P(q))") };
                let _ = write!(c, "zval *q = {}; if (UNEXPECTED(Z_TYPE_P(q) != {t})) goto @S; ", Self::sitio(t1, o.c1)); self.mata(o, &mut e);
                let q = self.pon(&mut e, r, L, x); c.push_str(&q);
            }
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_LIST_R" if o.t1 != K && o.t2 != 0 && mem => {
                let h = if o.tr & 8 != 0 { self.uso_cv(r) } else { self.pista(r, i) };
                if h == Pista::Otro || (o.tr & 8 != 0 && h == Pista::Cont) { return None }
                if n == "FETCH_DIM_R" { let k = self.clave(i, o, &e, &mut c); if let Some(kx) = &k { let q = self.elem_txt(kx, o, &e)?; let su = self.suelta_clave(o, &e, &k); self.mata(o, &mut e); let _ = write!(c, "{q}if (UNEXPECTED(!q)) goto @S; "); let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q); c.push_str(&su); return Some(self.sigue(i + 1, c, e)) } }
                if o.t2 == K && !self.clave_ent(o) { return None }
                if n == "FETCH_DIM_IS" && matches!(h, Pista::Cont | Pista::Letra) { return None }
                let t1 = e[sl(o.c1)].t; self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; let q = self.elem(o.t1, o.c1, &e)?;
                if n != "FETCH_LIST_R" { self.mata(o, &mut e); } else if temp(o.t2) { e[sl(o.c2)] = MEM }
                if h == Pista::Letra {
                    let (s, m) = if t1 == A { (format!("s{}", o.c1), format!("m{}", o.c1)) } else { let _ = write!(c, "char *s_ = NULL; zend_ulong m_ = 0; if (Z_TYPE_P(p{0}) == IS_STRING) {{ s_ = Z_STRVAL_P(p{0}); m_ = Z_STRLEN_P(p{0}); }} ", o.c1); ("s_".into(), "m_".into()) };
                    let p = self.pon(&mut e, r, C, "v");
                    let _ = write!(c, "zend_long v; if (EXPECTED((zend_ulong) k < {m})) v = (uint8_t) {s}[k]; else {{ {q}if (UNEXPECTED(!q) || UNEXPECTED(!una_letra(q = DER(q)))) goto @F; v = (uint8_t) Z_STRVAL_P(q)[0]; }} {p}");
                } else if n == "FETCH_DIM_IS" {
                    let p = self.pon(&mut e, r, T, "v");
                    let _ = write!(c, "{q}opn v = KZ(); if (!q) {{ if (UNEXPECTED(Z_TYPE_P({}) != IS_ARRAY)) goto @S; }} else {{ if (UNEXPECTED(!lee_t(DER(q), &v))) goto @F; }} {p}", Self::sitio(t1, o.c1));
                } else { let _ = write!(c, "{q}if (UNEXPECTED(!q)) goto @S; "); let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q); }
            }
            "FETCH_OBJ_R" if o.t2 == K && mem => {
                let h = if o.tr & 8 != 0 { self.uso_cv(r) } else { self.pista(r, i) };
                if h == Pista::Otro || (o.tr & 8 != 0 && h == Pista::Cont) { return None }
                let ob = self.objeto(o, &e)?; let _ = write!(c, "zval *q = prop({ob}, {}); if (UNEXPECTED(!q)) goto @S; ", o.ext & !1);
                let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q);
            }
            "FETCH_STATIC_PROP_R" | "FETCH_CONSTANT" | "FETCH_CLASS_CONSTANT" if mem => {
                let h = if o.tr & 8 != 0 { self.uso_cv(r) } else { self.pista(r, i) };
                if h == Pista::Otro || (o.tr & 8 != 0 && h == Pista::Cont) { return None }
                match n {
                    "FETCH_STATIC_PROP_R" => { let q = self.estatica(i, o, o.ext & !3)?; let _ = write!(c, "{q}if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF)) goto @S; "); }
                    "FETCH_CONSTANT" => { let _ = write!(c, "zend_constant *co = CACHE({}); if (UNEXPECTED(!co) || UNEXPECTED((uintptr_t) co & 1)) goto @S; zval *q = &co->value; if (Z_REFCOUNTED_P(q) && UNEXPECTED(GC_FLAGS(Z_COUNTED_P(q)) & GC_PERSISTENT)) goto @S; ", o.ext); }
                    _ if o.t2 == K && o.t1 == K => { let _ = write!(c, "zval *q = CACHE({} + 8); if (UNEXPECTED(!q)) goto @S; ", o.ext); }
                    _ if o.t2 == K && o.t1 == 0 && matches!(o.c1 & 15, 1 | 3) => { let _ = write!(c, "zend_class_entry *ce = {}; if (UNEXPECTED(!ce) || UNEXPECTED(CACHE({}) != (void *) ce)) goto @S; zval *q = CACHE({} + 8); ", if o.c1 & 15 == 1 { "X->func->common.scope" } else { "(Z_TYPE(X->This) == IS_OBJECT ? Z_OBJCE(X->This) : Z_CE(X->This))" }, o.ext, o.ext); }
                    _ => return None,
                }
                let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q);
            }
            "ISSET_ISEMPTY_STATIC_PROP" if mem => { let q = self.estatica(i, o, o.ext & !1)?; let _ = write!(c, "{q}if (UNEXPECTED(!q)) goto @S; "); return Some(self.vacio(i, o, e, c)) }
            "ISSET_ISEMPTY_PROP_OBJ" if o.t2 == K && mem => { let ob = self.objeto(o, &e)?; let _ = write!(c, "zval *q = prop({ob}, {}); if (UNEXPECTED(!q)) goto @S; ", o.ext & !1); return Some(self.vacio(i, o, e, c)) }
            "FETCH_STATIC_PROP_W" | "FETCH_STATIC_PROP_RW" if o.ext & 3 != 2 && mem => {
                if !self.sig_uso_w(r, i)? || self.hay_punteros(&e, 0) { return None }
                let q = self.estatica(i, o, o.ext & !3)?; let _ = write!(c, "uint32_t m; {q}if (UNEXPECTED(!(q = estatica_m(q, {}, &m))) || UNEXPECTED(Z_TYPE_P(q) != IS_ARRAY)) goto @S; p{r} = q; ", o.ext & !3); e[sl(r)] = Ra { t: W, l: false };
            }
            "FETCH_DIM_W" | "FETCH_DIM_RW" if o.t2 != 0 && o.t1 != K && mem => {
                let tabla = self.sig_uso_w(r, i)?; let k = self.clave(i, o, &e, &mut c); if k.is_none() { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                let su = self.suelta_clave(o, &e, &k); if temp(o.t2) { e[sl(o.c2)] = MEM }
                if self.hay_punteros(&e, o.c1) { return None }
                let q = if let Some(k) = &k { self.elem_ws(i, k, o, &e)? } else { self.elem_w(i, o, &e)? }; c.push_str(&q);
                if tabla { c.push_str("if (UNEXPECTED(Z_TYPE_P(q) != IS_ARRAY)) goto @S; "); }
                c.push_str(&su);
                self.mata(o, &mut e); e[sl(r)] = Ra { t: W, l: false }; let _ = write!(c, "p{r} = q; ");
            }
            "FETCH_OBJ_W" if o.t2 == K && o.ext & 3 != 2 && mem => {
                if !self.sig_uso_w(r, i)? || self.hay_punteros(&e, 0) { return None }
                let ob = self.objeto(o, &e)?;
                let _ = write!(c, "uint32_t m; zval *q = prop_m({ob}, {}, &m); if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) != IS_ARRAY)) goto @S; p{r} = q; ", o.ext & !3); e[sl(r)] = Ra { t: W, l: false };
            }
            "ASSIGN_DIM" if !res && self.n(i + 1) == "OP_DATA" && o.t1 != K && mem => {
                let d = &self.f.ops[i + 1]; let t1 = e[sl(o.c1)].t; let v = o.c1; let k = if o.t2 == 0 { None } else { self.clave(i, o, &e, &mut c) }; let txt = k.is_some(); let su = self.suelta_clave(o, &e, &k);
                if t1 == M && o.t1 == CV && !txt { self.garr.borrow_mut().insert(sl(v)); }
                if d.t1 != K { match e[sl(d.c1)].t { N | W => return None, M | A if d.t1 != CV || self.uso_cv(d.c1) != Pista::Num => return None, _ => {} } }
                let tv = self.toma("v", d.t1, d.o1, d.c1, &e, &mut c)?;
                if tv == T { c.push_str("if (UNEXPECTED(v.t == IS_UNDEF)) goto @F; "); }
                if o.t2 != 0 && !txt { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                if temp(d.t1) { e[sl(d.c1)] = MEM }
                if temp(o.t2) { e[sl(o.c2)] = MEM }
                if self.hay_punteros(&e, v) { return None }
                let (w, g) = (escribe("q", tv, "v"), escribe("&g", tv, "v"));
                match t1 {
                    W | M | A if txt && (t1 == W || o.t1 == CV) => { let _ = write!(c, "zval g; {g} X->opline = B + {i}; if (UNEXPECTED(!r_pon_{}({}, {}, &g))) goto @S; {su}{}", k.as_ref().unwrap().0, if t1 == W { format!("p{v}") } else { format!("DER(V({v}))") }, k.as_ref().unwrap().1, self.vistas(&e)); if t1 == W { e[sl(v)] = MEM; } }
                    A if o.t1 == CV && o.t2 == 0 => { let _ = write!(c, "zval g; {g} zval *z = DER(V({v})); if (EXPECTED(cabe(z, n{v}, w{v}))) {{ HashTable *h = Z_ARRVAL_P(z); ZVAL_COPY_VALUE(k{v} + n{v}, &g); w{v} = ++n{v}; h->nNumUsed = n{v}; h->nNumOfElements++; h->nNextFreeElement = n{v}; }} else {{ X->opline = B + {i}; if (UNEXPECTED(!r_anade(z, &g))) goto @S; {} }} ", self.vistas(&e)); }
                    A if o.t1 == CV => { let _ = write!(c, "zval *q = k{v} + k; if (EXPECTED((zend_ulong) k < w{v}) && EXPECTED(!Z_REFCOUNTED_P(q)) && EXPECTED(Z_TYPE_P(q) != IS_UNDEF)) {{ {w} }} else {{ zval g; {g} X->opline = B + {i}; if (UNEXPECTED(!r_pon(DER(V({v})), k, &g))) goto @S; {} }} ", self.vistas(&e)); }
                    W => { let _ = write!(c, "zval g; {g} X->opline = B + {i}; if (UNEXPECTED(!{})) goto @S; ", if o.t2 == 0 { format!("r_anade(p{v}, &g)") } else { format!("pon(p{v}, k, &g)") }); e[sl(v)] = MEM; }
                    _ => return None,
                }
                return Some(self.sigue(i + 2, c, e));
            }
            "ASSIGN_DIM_OP" if self.n(i + 1) == "OP_DATA" && o.t1 != K && o.t2 != 0 && mem => {
                let m = oper(o.ext)?; let d = &self.f.ops[i + 1];
                tb = self.toma("b", d.t1, d.o1, d.c1, &e, &mut c)?; let k = self.clave(i, o, &e, &mut c); if k.is_none() { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                if temp(d.t1) { e[sl(d.c1)] = MEM }
                let su = self.suelta_clave(o, &e, &k); if temp(o.t2) { e[sl(o.c2)] = MEM }
                if self.hay_punteros(&e, o.c1) { return None }
                let q = if let Some(k) = &k { self.elem_ws(i, k, o, &e)? } else { self.elem_w(i, o, &e)? }; c.push_str(&q); ta = self.lee("a", "q", self.u(), &mut c);
                let (t, p, x) = self.arit(m, ta, tb)?; let _ = write!(c, "{p}{} y_ = {x}; {} {su}", ctipo(t), escribe("q", t, "y_")); self.mata(o, &mut e);
                if res { let q = self.pon(&mut e, r, t, "y_"); c.push_str(&q); }
                return Some(self.sigue(i + 2, c, e));
            }
            "ASSIGN_OBJ" | "ASSIGN_OBJ_OP" | "ASSIGN_STATIC_PROP" | "ASSIGN_STATIC_PROP_OP" if self.n(i + 1) == "OP_DATA" && (n.contains("STATIC") || o.t2 == K) && mem => {
                let d = &self.f.ops[i + 1]; let suma = n.ends_with("_OP");
                if d.t1 != K && !suma { match e[sl(d.c1)].t { N | W => return None, M | A if d.t1 != CV || self.uso_cv(d.c1) != Pista::Num => return None, _ => {} } }
                tb = self.toma("b", d.t1, d.o1, d.c1, &e, &mut c)?;
                if tb == T { c.push_str("if (UNEXPECTED(b.t == IS_UNDEF)) goto @F; "); }
                if temp(d.t1) { e[sl(d.c1)] = MEM }
                if self.hay_punteros(&e, 0) { return None }
                let ca = if suma { d.ext } else { o.ext }; let q = if n.contains("STATIC") { format!("{}q = estatica_m(q, {ca}, &m)", self.estatica(i, o, ca)?) } else { format!("zval *q = prop_m({}, {ca}, &m)", self.objeto(o, &e)?) };
                let _ = write!(c, "uint32_t m; {q}; if (UNEXPECTED(!q) || UNEXPECTED(Z_REFCOUNTED_P(q))) goto @S; ");
                let (t, x) = if suma { ta = self.lee("a", "q", self.u(), &mut c); let (t, p, x) = self.arit(oper(o.ext)?, ta, tb)?; c.push_str(&p); (t, x) } else { (tb, "b".into()) };
                let _ = write!(c, "{} y_ = {x}; if (UNEXPECTED(!((m >> {}) & 1))) goto @S; {} ", ctipo(t), codigo(t, "y_"), escribe("q", t, "y_"));
                if res { let q = self.pon(&mut e, r, t, "y_"); c.push_str(&q); }
                return Some(self.sigue(i + 2, c, e));
            }
            "PRE_INC_OBJ" | "PRE_DEC_OBJ" | "POST_INC_OBJ" | "POST_DEC_OBJ" | "PRE_INC_STATIC_PROP" | "PRE_DEC_STATIC_PROP" | "POST_INC_STATIC_PROP" | "POST_DEC_STATIC_PROP" if (n.contains("STATIC") || o.t2 == K) && mem => {
                if self.hay_punteros(&e, 0) { return None }
                let q = if n.contains("STATIC") { format!("{}q = estatica_m(q, {}, &m)", self.estatica(i, o, o.ext)?, o.ext) } else { format!("zval *q = prop_m({}, {}, &m)", self.objeto(o, &e)?, o.ext) }; let (op, lim) = if n.contains("INC") { ("+", "ZEND_LONG_MAX") } else { ("-", "ZEND_LONG_MIN") };
                let _ = write!(c, "uint32_t m; {q}; if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) != IS_LONG) || UNEXPECTED(Z_LVAL_P(q) == {lim})) goto @S; zend_long a = Z_LVAL_P(q); Z_LVAL_P(q) = a {op} 1; ");
                if res { let q = self.pon(&mut e, r, L, &if n.starts_with("PRE") { format!("a {op} 1") } else { "a".into() }); c.push_str(&q); }
            }
            "ISSET_ISEMPTY_DIM_OBJ" if o.ext & 1 == 0 && o.t1 != K && o.t2 != 0 && mem => {
                let k = self.clave(i, o, &e, &mut c);
                if let Some(kx) = &k {
                    let q = self.elem_txt(kx, o, &e)?; let su = self.suelta_clave(o, &e, &k); let _ = write!(c, "{q}if (UNEXPECTED(!q) && UNEXPECTED(Z_TYPE_P({}) != IS_ARRAY)) goto @S; {su}", Self::sitio(e[sl(o.c1)].t, o.c1)); self.mata(o, &mut e);
                    return Some(self.cond(i, o, e, c, "q && Z_TYPE_P(DER(q)) > IS_NULL"));
                }
                if o.t2 == K && !self.clave_ent(o) { return None }
                if o.t2 != K && e[sl(o.c2)].t == M && !(o.t2 == CV && self.uso_cv(o.c2) == Pista::Num) { return None }
                let t1 = e[sl(o.c1)].t; self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; let q = self.elem(o.t1, o.c1, &e)?;
                let _ = write!(c, "{q}if (UNEXPECTED(!q) && UNEXPECTED(Z_TYPE_P({}) != IS_ARRAY)) goto @S; ", Self::sitio(t1, o.c1)); self.mata(o, &mut e);
                return Some(self.cond(i, o, e, c, "q && Z_TYPE_P(DER(q)) > IS_NULL"));
            }
            "FE_FETCH_R" if o.t2 == CV && self.gnum.borrow().contains(&sl(o.c2)) && mem => {
                let d = self.e.saltos(i)[0]; let v = o.c2;
                if e[sl(o.c1)].t != M { return None }
                let u = self.u(); let fin = e.clone(); let previo = matches!(e[sl(v)].t, M | A);
                let _ = write!(c, "zval *f = V({}); if (EXPECTED(Z_TYPE_P(f) == IS_ARRAY) && EXPECTED(HT_IS_PACKED(Z_ARRVAL_P(f)))) {{ HashTable *h = Z_ARRVAL_P(f); uint32_t x = Z_FE_POS_P(f); zval *q; do {{ if (UNEXPECTED(x >= h->nNumUsed)) goto @0; q = h->arPacked + x++; }} while (UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF)); ", o.c1);
                if previo { let _ = write!(c, "if (UNEXPECTED(Z_REFCOUNTED_P(V({v})))) goto @S; "); }
                self.lee("a", "DER(q)", u, &mut c); let _ = write!(c, "Z_FE_POS_P(f) = x; ");
                let p = self.pon(&mut e, v, u, "a"); c.push_str(&p);
                if res { let q = self.pon(&mut e, r, L, "x - 1"); c.push_str(&q); }
                c.push_str("goto @1; } ");
                let mut s = vec![Sal { a: d, e: fin, pre: String::new() }, Sal { a: i + 1, e, pre: String::new() }];
                let (mut c2, s2) = self.fuera(i, e0);
                for k in (0..s2.len()).rev() { c2 = c2.replace(&format!("goto @{k};"), &format!("goto @{};", k + 2)); }
                s.extend(s2); c.push_str(&c2);
                return Some((c, s));
            }
            "VERIFY_RETURN_TYPE" if o.t1 != 0 && o.t1 != K => {
                if matches!(e[sl(o.c1)].t, M | A | P | N) { return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?;
                let _ = write!(c, "if (UNEXPECTED(!(({} >> {}) & 1))) goto @S; ", if let Some(p) = &self.pura { format!("RT{}", p.0) } else { "ZEND_TYPE_PURE_MASK(X->func->common.arg_info[-1].type)".into() }, codigo(ta, "a"));
            }
            "RETURN" => {
                if !mem {
                    ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?;
                    if !matches!(ta, L | D | B | T | Z | C) { return None }
                    let q = match self.ret.get() { None => if matches!(ta, Z | C) { T } else { ta }, Some(x) if x == ta => ta, _ => T }; self.ret.set(Some(q));
                    if ta == T { c.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                    let _ = write!(c, "return {};", if q == T { opn(ta, "a") } else { "a".into() });
                    return Some((c, vec![]));
                }
                // Las variables de un archivo siguen vivas al terminar: las pueden leer una funcion de cierre o quien lo incluyo.
                if self.prin { c.push_str(&self.guarda_todo(&e)); } else if o.t1 != K { let s = sl(o.c1); c.push_str(&self.guarda(s, e[s])); }
                c.push_str(&self.e.cuerpo(i));
                return Some((c, vec![]));
            }
            "FRAMELESS_ICALL_2" => {
                let x = match self.f.sin_marco.get(&i)?.as_str() { "min" => "a < b ? a : b", "max" => "a > b ? a : b", _ => return None };
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if (ta, tb) != (L, L) { return None }
                self.mata(o, &mut e); let q = self.pon(&mut e, r, L, x); c.push_str(&q);
            }
            "INIT_FCALL" | "INIT_FCALL_BY_NAME" | "INIT_NS_FCALL_BY_NAME" | "INIT_METHOD_CALL" | "INIT_STATIC_METHOD_CALL" => return self.llamada(i, e0),
            _ => return None,
        }
        Some(self.sigue(i + 1, c, e))
    }
    /// Deja en el hueco r el valor apuntado por q, segun para que se vaya a usar.
    fn recoge(&self, e: &mut Est, r: i64, h: Pista, c: &mut String) -> String {
        match h {
            Pista::Cont => { e[sl(r)] = Ra { t: P, l: false }; format!("p{r} = DER(q); ") }
            Pista::Letra => { self.lee("v", "DER(q)", C, c); self.pon(e, r, C, "v") }
            _ => { let u = if h == Pista::Verd { T } else { self.u() }; self.lee("v", "DER(q)", u, c); self.pon(e, r, u, "v") }
        }
    }
    /// Quien usa el puntero que se va a modificar: Some(true) si como tabla, Some(false) si como numero (++), None si otra cosa.
    fn sig_uso_w(&self, r: i64, i: usize) -> Option<bool> {
        let k = (i + 1..self.f.ops.len()).find(|k| { let o = &self.f.ops[*k]; (temp(o.t1) && o.c1 == r) || (temp(o.t2) && o.c2 == r) })?;
        if self.f.ops[k].c1 != r { return None }
        match self.n(k) { "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" => Some(true), "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" => Some(false), _ => None }
    }

    /// Llamada entera (preparar, argumentos y llamar) a una funcion de C equivalente o a una funcion pura. Si algo falla dentro, se repite desde el principio con PHP.
    fn llamada(&self, i: usize, e0: &Est) -> Option<Paso> {
        let (nom, corto) = self.nombre(i)?;
        let propia = self.pura.as_ref().filter(|_| self.f.nombre.to_lowercase() == nom).map(|p| Pura { id: p.0.clone(), par: p.1.clone(), ret: p.2.unwrap_or(M) });
        // Una funcion sin tipos escritos puede tener dos versiones: con sus parametros enteros y con decimales («nombre#d»).
        let mut hay: Vec<(String, Pura)> = [nom.clone(), format!("{nom}#d")].into_iter().filter_map(|k| self.puras.get(&k).map(|p| (k, p.clone()))).collect();
        if let Some(p) = propia { let k = if p.id.ends_with('x') { format!("{nom}#d") } else { nom.clone() }; hay.retain(|x| x.0 != k); hay.push((k, p)); }
        let pura = hay.first();
        // Solo DO_ICALL dice por si mismo que es la funcion de PHP; en los demas casos se mira la que PHP encontro la primera vez.
        let es_php = format!("if (UNEXPECTED(!es_interna(CACHE({}), {}))) goto @S; ", self.f.ops[i].res, corto.len());
        if pura.is_none() && self.n(i) != "INIT_FCALL" && matches!(corto.as_str(), "strlen" | "count") && self.pura.is_none() && self.n(i + 1).starts_with("SEND_VAR") && self.f.ops[i + 1].t2 != K && self.f.ops[i + 1].t1 == CV && self.n(i + 2).starts_with("DO_") {
            let c1 = self.f.ops[i + 1].c1; if !matches!(e0[sl(c1)].t, M | A) { return None }
            let (t, x) = if corto == "strlen" { ("IS_STRING", "Z_STRLEN_P(q)") } else { ("IS_ARRAY", "zend_hash_num_elements(Z_ARRVAL_P(q))") };
            let mut e = e0.clone(); let mut c = format!("{es_php}zval *q = DER(V({c1})); if (UNEXPECTED(Z_TYPE_P(q) != {t})) goto @S; "); let o = &self.f.ops[i + 2];
            if o.tr & 14 != 0 { let p = self.pon(&mut e, o.res as i64, L, x); c.push_str(&p); }
            return Some(self.sigue(i + 3, c, e));
        }
        if pura.is_none() && !intrinseca(&corto) { return None }
        let mut e = e0.clone(); let mut c = String::from("{ "); let mut arg: Vec<(Ty, String)> = vec![]; let mut j = i + 1;
        loop {
            if j >= self.f.ops.len() { return None }
            let o = &self.f.ops[j];
            match self.n(j) {
                "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "SEND_VAR_EX" if o.t2 != K => {
                    let v = format!("v{i}_{}", arg.len()); let mut p = String::new();
                    let t = self.toma("a", o.t1, o.o1, o.c1, &e, &mut p)?;
                    if t == T { p.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                    let _ = write!(c, "{} {v}; {{ {p}{v} = a; }} ", ctipo(t)); arg.push((t, v)); self.mata(o, &mut e); j += 1;
                }
                "DO_ICALL" | "DO_UCALL" | "DO_FCALL_BY_NAME" | "DO_FCALL" => break,
                "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT" | "CAST" | "FETCH_DIM_R" | "FETCH_OBJ_R" | "STRLEN" | "COUNT" | "POW" | "INIT_FCALL" | "INIT_FCALL_BY_NAME" | "INIT_NS_FCALL_BY_NAME" | "INIT_METHOD_CALL" | "INIT_STATIC_METHOD_CALL" | "FETCH_CONSTANT" | "FETCH_CLASS_CONSTANT" | "FETCH_STATIC_PROP_R" | "NOP" | "FRAMELESS_ICALL_2" => {
                    let (t, mut s) = self.nativo(j, &e)?;
                    if s.len() != 1 || !t.ends_with("goto @0;") { return None }
                    let _ = write!(c, "{{ {} }} ", &t[..t.len() - 8]); let q = s.pop().unwrap(); e = q.e;
                    if q.a <= j { return None }
                    j = q.a;
                }
                _ => return None,
            }
        }
        let o = &self.f.ops[j]; let (t, x): (Ty, String);
        if !hay.is_empty() {
            let (clave, p) = hay.iter().find(|(k, p)| arg.len() == p.par.len() && p.par.iter().zip(&arg).all(|(q, (t, _))| q == t || (matches!(q, L | D) && *t == T) || ((*q, *t) == (D, L) && !k.ends_with("#d"))))?;
            let mut l = vec![];
            for (q, (t, v)) in p.par.iter().zip(&arg) {
                l.push(match (q, t) {
                    (L, L) | (D, D) | (B, B) => v.clone(), (D, L) => format!("(double) {v}"),
                    (L, T) => { let _ = write!(c, "if (UNEXPECTED({v}.t != IS_LONG)) goto @F; "); format!("{v}.l") }
                    (D, T) if clave.ends_with("#d") => { let _ = write!(c, "if (UNEXPECTED({v}.t != IS_DOUBLE)) goto @F; "); format!("DBL({v})") }
                    (D, T) => { let _ = write!(c, "if (UNEXPECTED(!NUMERO({v}))) goto @F; "); format!("DE({v})") }
                    _ => return None,
                })
            }
            // Como se sabe que la funcion es esa: 0, por la cache de la llamada; 1, un metodo de $this; 2, uno estatico; 3, uno de un objeto que hay en una variable.
            let lla = &self.f.ops[i]; let ca = lla.res; let modo = match self.n(i) { "INIT_METHOD_CALL" if lla.t1 == 0 => 1, "INIT_METHOD_CALL" if lla.t1 == CV => 3, "INIT_METHOD_CALL" => return None, "INIT_STATIC_METHOD_CALL" => 2, _ => 0u8 };
            if modo == 3 && (self.pura.is_some() || e0[sl(lla.c1)].t != M) { return None }
            self.llama.borrow_mut().insert((ca as i64, clave.clone(), modo));
            if p.ret == M { return Some((String::from("goto @F;"), vec![])) }   // aun no se sabe que devuelve: en la siguiente vuelta
            if self.pura.is_none() { let _ = write!(c, "{}if (UNEXPECTED(!OK{}(CACHE({}), ce_)) || UNEXPECTED(!hueco_pila())) goto @S; ", match modo {
                0 => "zend_class_entry *ce_ = NULL; ".into(), 2 => format!("zend_class_entry *ce_ = NULL; if (UNEXPECTED(!es_estatica(CACHE({})))) goto @S; ", ca + 8), 1 => format!("zend_class_entry *ce_ = Z_OBJCE(X->This); if (UNEXPECTED(CACHE({ca}) != (void *) ce_)) goto @S; "),
                _ => format!("zend_object *ob_ = obj_de(V({})); if (UNEXPECTED(!ob_) || UNEXPECTED(CACHE({ca}) != (void *) ob_->ce)) goto @S; zend_class_entry *ce_ = ob_->ce; ", lla.c1),
            }, p.id, if modo == 0 { ca } else { ca + 8 }); }
            let _ = write!(c, "{} y{i} = N{}({}); if (UNEXPECTED(aborta)) {{ {}goto @F; }} ", ctipo(p.ret), p.id, l.join(", "), if self.pura.is_none() { format!("aborta = 0; CASTIGA({}); ", p.id) } else { String::new() });
            t = p.ret; x = format!("y{i}");
        } else {
            if self.n(j) != "DO_ICALL" { if self.pura.is_some() { return None } c.push_str(&es_php); }
            let a: Vec<(Ty, &str)> = arg.iter().map(|x| (x.0, x.1.as_str())).collect(); let mut d = vec![]; let mut pd = String::new();
            for (t, v) in &a { match t { L => d.push(format!("(double) {v}")), D => d.push(v.to_string()), T => { let _ = write!(pd, "if (UNEXPECTED(!NUMERO({v}))) goto @F; "); d.push(format!("DE({v})")) } _ => {} } }
            (t, x) = match (corto.as_str(), a.as_slice()) {
                ("round", [_]) if d.len() == 1 => { c.push_str(&pd); (D, format!("_php_math_round({}, 0, PHP_ROUND_HALF_UP)", d[0])) }
                ("round", [(L | D | T, _), (L, w)]) => { let _ = write!(c, "{pd}if (UNEXPECTED((zend_ulong) {w} > 15)) goto @S; "); (D, format!("_php_math_round({}, (int) {w}, PHP_ROUND_HALF_UP)", d[0])) }
                ("ord", [(C, v)]) => (L, v.to_string()),
                ("sqrt" | "sin" | "cos" | "tan" | "atan" | "exp" | "floor" | "ceil", [_]) if d.len() == 1 => { c.push_str(&pd); (D, format!("{corto}({})", d[0])) }
                ("fmod" | "atan2", [_, _]) if d.len() == 2 => { c.push_str(&pd); (D, format!("{corto}({}, {})", d[0], d[1])) }
                ("abs", [(L, v)]) => { let _ = write!(c, "if (UNEXPECTED({v} == ZEND_LONG_MIN)) goto @S; "); (L, format!("({v} < 0 ? -{v} : {v})")) }
                ("abs", [(D, v)]) => (D, format!("fabs({v})")),
                ("intdiv", [(L, v), (L, w)]) => { let _ = write!(c, "if (UNEXPECTED((zend_ulong) {w} + 1 <= 1)) goto @S; "); (L, format!("{v} / {w}")) }
                ("min" | "max", [(L, v), (L, w)]) => (L, format!("({v} {} {w} ? {v} : {w})", if corto == "min" { "<" } else { ">" })),
                _ => return None,
            };
        }
        if o.tr & 14 != 0 { let q = self.pon(&mut e, o.res as i64, t, &x); c.push_str(&q); }
        c.push_str("} "); Some(self.sigue(j + 1, c, e))
    }
    /// Lo que no se sabe hacer en registros: se guarda todo en el marco, lo hace el codigo de siempre y se vuelve a cargar lo que haya podido cambiar.
    fn fuera(&self, i: usize, e0: &Est) -> Paso {
        let o = &self.f.ops[i]; let n = self.n(i); let mut c = self.guarda_todo(e0); let ncv = self.f.last_var as usize; let ultima = i + 1 >= self.f.ops.len();
        let mut e: Est = e0.iter().map(|r| match r.t { A | P | W | M => MEM, t => Ra { t, l: true } }).collect(); self.mata(o, &mut e);
        let mut nuevo: BTreeSet<usize> = (0..ncv).filter(|s| e0[*s].t == A).collect();
        let data = !ultima && self.n(i + 1) == "OP_DATA"; let d = if data { Some(&self.f.ops[i + 1]) } else { None };
        if let Some(d) = d { if temp(d.t1) { e[sl(d.c1)] = MEM } }
        let lee = matches!(n, "ECHO" | "CONCAT" | "FAST_CONCAT" | "ROPE_INIT" | "ROPE_ADD" | "ROPE_END" | "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_OBJ_R" | "FETCH_OBJ_IS" | "ISSET_ISEMPTY_CV" | "ISSET_ISEMPTY_DIM_OBJ" | "ISSET_ISEMPTY_PROP_OBJ"
            | "BOOL" | "BOOL_NOT" | "CAST" | "QM_ASSIGN" | "COUNT" | "STRLEN" | "TYPE_CHECK" | "INSTANCEOF" | "FE_RESET_R" | "CASE" | "CASE_STRICT" | "IN_ARRAY" | "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" | "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "POW" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT"
            | "SPACESHIP" | "COALESCE" | "FREE" | "NEW" | "RETURN" | "INIT_FCALL" | "INIT_METHOD_CALL" | "FRAMELESS_ICALL_0" | "FRAMELESS_ICALL_1" | "FRAMELESS_ICALL_2" | "FRAMELESS_ICALL_3") || n.starts_with("IS_") || (matches!(n, "INIT_ARRAY" | "ADD_ARRAY_ELEMENT") && o.ext & 1 == 0);
        let solo1 = matches!(n, "ASSIGN" | "ASSIGN_OP" | "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" | "ASSIGN_OBJ" | "ASSIGN_OBJ_OP");
        let mut toca = vec![];
        if o.tr & 14 != 0 { toca.push(o.res as i64) }
        if !lee { if o.t1 == CV { toca.push(o.c1) } if o.t2 == CV && !solo1 { toca.push(o.c2) } if let Some(d) = d { if d.t1 == CV && !solo1 { toca.push(d.c1) } } }
        for c in toca { let s = sl(c); e[s] = MEM; if s < ncv { nuevo.insert(s); } }
        // En el codigo suelto de un archivo las variables son globales: cualquier llamada puede cambiarlas o convertirlas en referencias.
        if self.prin { for s in 0..ncv { e[s] = MEM; nuevo.insert(s); } }
        let (gn, ga) = (self.gnum.borrow().clone(), self.garr.borrow().clone()); let mut pre = String::new();
        // Todo esta guardado: si al volver a cargar un numero no lo es, sigue la version de siempre en el destino (@G).
        for s in nuevo { if ga.contains(&s) { pre.push_str(&Self::vista(of(s))); e[s] = Ra { t: A, l: true }; } else if gn.contains(&s) { let u = self.u(); pre.push_str(&self.carga(s, u, "@G")); e[s] = Ra { t: u, l: true }; } }
        // Destinos: las etiquetas L que nombra el codigo de siempre.
        let txt = self.e.cuerpo(i).trim_end().to_string(); let mut sal: Vec<Sal> = vec![]; let mut out = String::new(); let mut rest = txt.as_str();
        let mut arista = |a: usize| -> usize { if let Some(k) = sal.iter().position(|x| x.a == a) { return k } sal.push(Sal { a, e: e.clone(), pre: pre.clone() }); sal.len() - 1 };
        loop {
            let (p, q) = (rest.find("goto L"), rest.find("SALTA_SI("));
            let (pos, largo, salta) = match (p, q) { (None, None) => break, (Some(p), Some(q)) if q < p => (q, 9, true), (None, Some(q)) => (q, 9, true), (Some(p), _) => (p, 6, false) };
            out.push_str(&rest[..pos]); rest = &rest[pos + largo..];
            let fin = rest.find(|x: char| !x.is_ascii_digit()).unwrap_or(rest.len()); let a: usize = rest[..fin].parse().unwrap(); rest = &rest[fin..]; let k = arista(a);
            if salta { let _ = write!(out, "if (opline == B + {a}) goto @{k}"); rest = &rest[1..]; } else { let _ = write!(out, "goto @{k}"); }
        }
        out.push_str(rest);
        if !out.ends_with("return;") && self.e.clase(n) != Clase::Sale && !ultima && !matches!(n, "JMP" | "FE_FETCH_R" | "FE_FETCH_RW") { let k = arista(i + 1); let _ = write!(out, " goto @{k};"); }
        else if !out.ends_with(';') { out.push_str(" return;"); }
        c.push_str(&out); (c, sal)
    }
    fn paso(&self, i: usize, e: &Est) -> (Paso, bool) { match self.nativo(i, e) { Some(p) => (p, true), None => (self.fuera(i, e), false) } }

    fn inicio(&self) -> usize { self.f.ops.iter().take_while(|o| matches!(self.e.n(o), "RECV" | "RECV_INIT")).count() }
    fn entrada(&self) -> Est {
        let mut e = vec![MEM; self.ns];
        for s in 0..self.f.last_var as usize {
            let m = self.f.ops.iter().find(|o| self.e.n(o) == "RECV" && o.res as usize == of(s)).map_or(0, |o| o.c2 as u32); let ra = |t| Ra { t, l: true };
            e[s] = if let Some(p) = &self.pura { if s < p.1.len() { Ra { t: p.1[s], l: false } } else { ra(N) } }
                else if s >= self.f.args as usize && !self.prin { ra(N) }
                else if m == 16 { ra(L) } else if m == 32 { ra(D) } else if m == 12 { ra(B) }
                else if self.garr.borrow().contains(&s) { ra(A) } else if self.gnum.borrow().contains(&s) { ra(self.u()) } else { MEM };
        }
        e
    }
    /// Tipos de cada hueco al llegar a cada instruccion.
    fn analiza(&self) -> Vec<Option<Est>> {
        loop {
            let g = (self.gnum.borrow().len(), self.garr.borrow().len()); let mut st: Vec<Option<Est>> = vec![None; self.f.ops.len()]; let ini = self.inicio();
            st[ini] = Some(self.entrada()); let mut pend = BTreeSet::from([ini]);
            while let Some(i) = pend.pop_first() {
                let e = st[i].clone().unwrap();
                let sal = match self.nativo(i, &e) { Some(p) => p.1, None if self.pura.is_some() => continue, None => self.fuera(i, &e).1 };
                for s in sal {
                    let nuevo = match &st[s.a] { None => s.e, Some(v) => v.iter().zip(&s.e).map(|(a, b)| Self::une(*a, *b)).collect() };
                    if st[s.a].as_ref() != Some(&nuevo) { st[s.a] = Some(nuevo); pend.insert(s.a); }
                }
            }
            if g == (self.gnum.borrow().len(), self.garr.borrow().len()) { return st }
        }
    }
    fn nuevo(e: &'a Emisor<'a>, modo: u8, puras: &'a Puras, pura: Option<(String, Vec<Ty>, Option<Ty>)>) -> Self {
        let f = e.f; let mut m = 80 + 16 * f.last_var as i64;
        for o in &f.ops { if o.t1 & 14 != 0 { m = m.max(o.c1 + 16) } if o.t2 & 14 != 0 { m = m.max(o.c2 + 16) } if o.tr & 14 != 0 { m = m.max(o.res as i64 + 16) } }
        Reg { e, f, modo, pura, puras, gnum: Default::default(), garr: Default::default(), usa_u: Cell::new(false), usa_k: Cell::new(false), ret: Cell::new(None), llama: Default::default(), ns: sl(m), prin: f.nombre.ends_with("{archivo}"), usos: Default::default() }
    }
    fn declara(&self) -> String { (0..self.ns).map(|s| { let o = of(s); format!("\tzend_long l{o}; double d{o}; opn t{o}; zval *p{o}, *k{o}; zend_ulong n{o}, w{o}, m{o}; char *s{o};\n") }).collect() }
    /// El codigo de todas las instrucciones alcanzables. `sale(i, estado, motivo)` da lo que se hace al abandonar.
    fn cuerpo(&self, st: &[Option<Est>], sale: &dyn Fn(usize, &Est, char) -> String) -> String {
        let m = self.modo; let mut c = String::new();
        for (i, e) in st.iter().enumerate() {
            let Some(e) = e else { continue };
            let ((mut t, sal), nat) = if self.pura.is_some() { match self.nativo(i, e) { Some(p) => (p, true), None => ((String::from("goto @S;"), vec![]), false) } } else { self.paso(i, e) };
            for x in ['F', 'O', 'S'] { if t.contains(&format!("@{x}")) { t = t.replace(&format!("@{x}"), &format!("{x}{m}_{i}")); let _ = write!(t, "\n\t{x}{m}_{i}: {}", sale(i, e, x)); } }
            for k in (0..sal.len()).rev() { t = t.replace(&format!("goto @{k}"), &format!("goto X{m}_{i}_{k}")); }
            let _ = writeln!(c, "T{m}_{i}: /* {} {} */ {{ {t}", self.n(i), if nat { "" } else { "-- PHP" });
            for (k, s) in sal.iter().enumerate() { let _ = writeln!(c, "\tX{m}_{i}_{k}: {}{}goto T{m}_{};", s.pre.replace("@G", &format!("L{}", s.a)), self.conv(&s.e, st[s.a].as_ref().unwrap()), s.a); }
            c.push_str("}\n");
        }
        c
    }
}
fn intrinseca(n: &str) -> bool { matches!(n, "ord" | "round" | "sqrt" | "sin" | "cos" | "tan" | "atan" | "exp" | "floor" | "ceil" | "fmod" | "atan2" | "abs" | "intdiv" | "min" | "max") }
fn oper(x: u32) -> Option<&'static str> { Some(match x { 1 => "ADD", 2 => "SUB", 3 => "MUL", 4 => "DIV", 5 => "MOD", 6 => "SL", 7 => "SR", 9 => "BW_OR", 10 => "BW_AND", 11 => "BW_XOR", 12 => "POW", _ => return None }) }

pub struct Registros { pub decl: String, pub cola: String, pub reentra: BTreeSet<usize> }
/// Version en registros de la funcion, o None si no tiene bucles que lo merezcan.
/// Modos: lo que no se sabe de que tipo es se supone entero (0), decimal (1) o cualquiera (2); 3, ademas, las cuentas que desbordan pasan a decimal sin salir; 4, ademas, las claves de las tablas pueden ser textos; 9, apagada.
pub fn registros(e: &Emisor, puras: &Puras) -> Option<Registros> {
    let mut r = con_bucles(e, puras); let nom = e.f.nombre.to_lowercase();
    let d: String = [(nom.clone(), e.id.to_string()), (format!("{nom}#d"), format!("{}x", e.id))].iter().filter_map(|(k, id)| puras.get(k).filter(|p| p.id == *id)).filter_map(|p| directa(e, p)).collect(); if d.is_empty() { return r }
    // La entrada: primero la funcion de C; si no puede ser, lo de siempre.
    let ini = e.f.ops.iter().take_while(|o| matches!(e.n(o), "RECV" | "RECV_INIT")).count(); let g = r.get_or_insert_with(|| Registros { decl: String::new(), cola: String::new(), reentra: BTreeSet::new() });
    let sigue = if g.reentra.insert(ini) { format!("G{ini}") } else { g.cola = g.cola.replacen(&format!("R{ini}: "), &format!("RB{ini}: "), 1); format!("RB{ini}") };
    g.cola = format!("R{ini}: {d}goto {sigue};\n{}", g.cola);
    r
}
/// Una funcion pura llamada desde PHP: se calcula con la funcion de C, el resultado se deja en el hueco de un RETURN y se sale por ese RETURN.
fn directa(e: &Emisor, p: &Pura) -> Option<String> {
    let f = e.f; let i = (0..f.ops.len()).find(|i| e.n(&f.ops[*i]) == "RETURN" && f.ops[*i].t1 & 14 != 0)?;
    let mut c = String::from("if (EXPECTED(1"); let mut a = vec![];
    for (k, t) in p.par.iter().enumerate() { let o = of(k); match t { D => { let _ = write!(c, " && Z_TYPE_P(V({o})) == IS_DOUBLE"); a.push(format!("Z_DVAL_P(V({o}))")) } B => { let _ = write!(c, " && (Z_TYPE_P(V({o})) | 1) == IS_TRUE"); a.push(format!("Z_TYPE_P(V({o})) == IS_TRUE")) } _ => { let _ = write!(c, " && Z_TYPE_P(V({o})) == IS_LONG"); a.push(format!("Z_LVAL_P(V({o}))")) } } }
    let _ = write!(c, ") && OK{}(X->func, Z_TYPE(X->This) == IS_OBJECT ? Z_OBJCE(X->This) : NULL) && hueco_pila()) {{ {} y = N{}({}); if (UNEXPECTED(aborta)) {{ aborta = 0; CASTIGA({}); }} else {{ {} {} }} }} ", p.id, ctipo(p.ret), p.id, a.join(", "), p.id, escribe(&format!("V({})", f.ops[i].c1), p.ret, "y"), e.cuerpo(i).trim_end());
    Some(c)
}
fn con_bucles(e: &Emisor, puras: &Puras) -> Option<Registros> {
    let f = e.f; let nop = f.ops.len();
    if f.flags & (1 << 24) != 0 || nop > 4000 { return None }   // generadores, no
    for o in &f.ops {
        let n = e.n(o);
        if matches!(n, "INCLUDE_OR_EVAL" | "FETCH_R" | "FETCH_W" | "FETCH_RW" | "FETCH_IS" | "FETCH_UNSET" | "FETCH_FUNC_ARG" | "UNSET_VAR" | "ISSET_ISEMPTY_VAR" | "RECV_VARIADIC" | "YIELD" | "GENERATOR_CREATE" | "USER_OPCODE" | "FAST_CALL" | "FAST_RET") { return None }
        if n.starts_with("INIT_") && n.contains("FCALL") && o.t2 == K { for k in o.o2..o.o2 + 3 { if let Some(Lit::Txt(v)) = f.lits.get(k as usize) { if matches!(v.to_ascii_lowercase().as_slice(), b"extract" | b"compact" | b"parse_str" | b"mb_parse_str" | b"get_defined_vars" | b"func_get_args" | b"func_get_arg") { return None } } } }
    }
    let mut prof = vec![0i32; nop]; let mut cab = BTreeSet::new();
    for i in 0..nop { for d in e.saltos(i) { if d <= i { cab.insert(d); for x in d..=i { prof[x] += 1 } } } }
    // Sin bucles, solo si es corta y casi todo son cuentas: suele llamarla el bucle de otra.
    let corta = cab.is_empty(); if corta { if nop > 60 || f.nombre.ends_with("{archivo}") { return None } prof.fill(1); }
    let modos: Vec<Reg> = [0u8, 1, 2, 3, 4].into_iter().map(|m| Reg::nuevo(e, m, puras, None)).collect(); let st: Vec<Vec<Option<Est>>> = modos.iter().map(|m| m.analiza()).collect();
    // Solo si la mayor parte del trabajo de dentro de los bucles se puede hacer en registros (lo mas metido cuenta mas).
    let (mut a, mut b) = (0f64, 0f64);
    for i in 0..nop { if let Some(x) = &st[2][i] { if prof[i] > 0 && !matches!(e.n(&f.ops[i]), "NOP" | "RECV" | "RECV_INIT" | "RETURN" | "VERIFY_RETURN_TYPE") { let p = 8f64.powi(prof[i].min(6)); b += p; if modos[2].nativo(i, x).is_some() { a += p } } } }
    if std::env::var_os("OPMELT_DIAG").is_some() { let m = prof.iter().max().unwrap(); eprintln!("{} {}: {:.2} fuera: {}", e.id, f.nombre, a / b, (0..nop).filter(|i| prof[*i] >= (*m - 1).max(1) && st[2][*i].as_ref().map_or(false, |x| modos[2].nativo(*i, x).is_none())).map(|i| format!("{}{}", e.n(&f.ops[i]), if prof[i] == *m { "*" } else { "" })).collect::<Vec<_>>().join(" ")); }
    if b == 0.0 || a / b < if corta { 0.8 } else { 0.5 } || corta && a < 8.0 * 4.0 { return None }
    let mut re: BTreeSet<usize> = cab; re.insert(modos[0].inicio());
    for i in 0..nop - 1 { let n = e.n(&f.ops[i]); if e.clase(n) == Clase::Llama || n == "DO_UCALL" { re.insert(i + 1); } }
    let mut lista: Vec<u8> = if modos[0].usa_u.get() { vec![0, 1, 2, 3] } else { vec![2, 3] }; let cuatro = modos[2].usa_k.get(); if cuatro { lista.push(4); }
    re.retain(|i| e.n(&f.ops[*i]) != "OP_DATA" && lista.iter().all(|m| st[*m as usize][*i].as_ref().map_or(false, |e| e.iter().all(|r| !matches!(r.t, P | W)))));
    if re.is_empty() { return None }
    let mut c = String::new();
    for i in &re {
        let _ = write!(c, "R{i}: if (UNEXPECTED(modo == 9)) {{ if (++espera < 100000) goto G{i}; espera = 0; modo = {}; }} switch (modo) {{", lista[0]);
        for m in &lista { let r = &modos[*m as usize]; let _ = write!(c, " case {m}: "); for (s, x) in st[*m as usize][*i].as_ref().unwrap().iter().enumerate() { c.push_str(&r.carga(s, x.t, &format!("RF{i}"))); } let _ = write!(c, "goto T{m}_{i};"); }
        let _ = writeln!(c, " default: goto G{i}; }}\n\tRF{i}: if (++fallos > 40) {{ fallos = 0; modo = modo < 2 ? modo + 1 : {}; }} goto G{i};", if cuatro { "modo == 4 ? 9 : 4" } else { "9" });
    }
    for m in &lista {
        let (r, m) = (&modos[*m as usize], *m);
        c.push_str(&r.cuerpo(&st[m as usize], &|i, e, x| {
            let (lim, sig) = match x { 'F' if m < 2 => (8, m + 1), 'F' if m < 4 && cuatro => (8, 4), 'F' => (2000, 9), 'O' if m < 3 => (8, 3), 'O' => (8, 9), _ => (20000, 9) };
            format!("{}if (++fallos > {lim}) {{ fallos = 0; modo = {sig}; }} goto G{i};", r.guarda_todo(e))
        }));
    }
    Some(Registros { decl: format!("\tstatic uint32_t modo = {}, fallos, espera;\n{}", std::env::var("OPMELT_MODO").ok().and_then(|x| x.parse().ok()).filter(|x| lista.contains(x)).unwrap_or(lista[0]),   // solo para las pruebas: empezar por otro modo
        modos[0].declara()), cola: c, reentra: re })
}
/// Busca las funciones puras y da su codigo. Una funcion puede llamar a otra pura ya encontrada o a si misma.
pub fn puras(todas: &[Emisor]) -> (Puras, String) {
    let mut p = Puras::new(); let mut veces: BTreeMap<String, usize> = BTreeMap::new(); let mut cod = String::new();
    for e in todas { let n = e.f.nombre.to_lowercase(); if let Some((_, m)) = n.split_once("::") { *veces.entry(format!("::{m}")).or_insert(0) += 1; } *veces.entry(n).or_insert(0) += 1; }
    loop {
        let antes = p.len();
        for (e, var) in todas.iter().flat_map(|e| [(e, L), (e, D)]) {
            let f = e.f; let nom = f.nombre.to_lowercase(); let base = &e.id; let (id, clave) = if var == L { (base.to_string(), nom.clone()) } else { (format!("{base}x"), format!("{nom}#d")) }; let id = &id; let mut libre = false;
            if veces[&nom] > 1 || p.contains_key(&clave) || nom.contains('{') || f.flags & (1 << 24 | 1 << 14 | 1 << 12) != 0 || f.ops.len() > 400 { continue }
            let par: Option<Vec<Ty>> = (0..f.args as usize).map(|k| f.ops.get(k).filter(|o| e.n(o) == "RECV" && o.res as usize == of(k)).and_then(|o| match o.c2 as u32 { 16 => Some(L), 32 => Some(D), 12 => Some(B), 1022 => { libre = true; Some(var) } _ => None })).collect();
            let Some(par) = par else { continue };
            if var == D && !libre { continue }
            let (mut ret, mut vale) = (None, None);
            for _ in 0..4 {
                let r = Reg::nuevo(e, 2, &p, Some((id.clone(), par.clone(), ret))); r.ret.set(ret); let st = r.analiza(); let y = r.ret.get();
                if y.is_none() { break }
                if y == ret { vale = Some((r, st)); break }
                ret = y;
            }
            let Some((r, st)) = vale else { continue };
            let (mut a, mut b) = (0, 0);
            for (i, x) in st.iter().enumerate() { if let Some(x) = x { b += 1; if r.nativo(i, x).is_some() { a += 1 } } }
            if a * 10 < b * 8 { continue }
            let ty = ret.unwrap(); let cu = r.cuerpo(&st, &|_, _, _| "goto falla;".into()); let ini = r.inicio();
            let mut firma = par.iter().enumerate().map(|(k, t)| format!("{} {}{}", ctipo(*t), if *t == D { "d" } else { "l" }, of(k))).collect::<Vec<_>>().join(", ");
            if firma.is_empty() { firma = "void".into() }
            let mut decl = r.declara();
            for (k, t) in par.iter().enumerate() { let o = of(k); decl = decl.replace(&if *t == D { format!("double d{o};") } else { format!("zend_long l{o};") }, ""); }
            // Antes de entrar desde PHP: que las llamadas de dentro sigan yendo a las mismas funciones (lo dice la cache de llamadas de PHP, que se llena la primera vez).
            let mut ok = String::from("1");
            for (c, n, modo) in r.llama.borrow().iter() {
                let f = if *modo == 0 { *c } else { c + 8 }; if *modo == 1 { let _ = write!(ok, " && rc && ce && *(zend_class_entry **) ((char *) rc + {c}) == ce"); }
                if *modo == 2 { let _ = write!(ok, " && rc && es_estatica(*(zend_function **) ((char *) rc + {f}))"); } let _ = write!(ok, " && rc && {}", if *n == clave { format!("*(zend_function **) ((char *) rc + {f}) == g") } else { format!("OK{}(*(zend_function **) ((char *) rc + {f}), {})", p[n].id, if *modo == 1 { "ce" } else { "NULL" }) });
            }
            let _ = write!(cod, "/* {} */ extern OCULTO char P{base}_0[]; static uint32_t RT{id}, NO{id}, CA{id};\nstatic int OK{id}(zend_function *g, zend_class_entry *ce) {{ if (UNEXPECTED(NO{id})) {{ NO{id}--; return 0; }} if (UNEXPECTED(!g) || g->type != ZEND_USER_FUNCTION || g->op_array.opcodes->handler != (const void *) P{base}_0 || !por_valor(g)) return 0; void **rc = RUN_TIME_CACHE(&g->op_array); if (!({ok})) return 0; uint32_t rt = g->common.fn_flags & ZEND_ACC_HAS_RETURN_TYPE ? ZEND_TYPE_PURE_MASK(g->common.arg_info[-1].type) : ~0u; if (RT{id} && RT{id} != rt) return 0; RT{id} = rt; return 1; }}\nstatic {} N{id}({firma})\n{{\n{decl}\tif (UNEXPECTED(sin_pila()) || INTERRUMPE()) goto falla;\n\tgoto T2_{ini};\n{cu}falla: aborta = 1; return {};\n}}\n", f.nombre.replace("*/", ""), ctipo(ty), if ty == T { "KZ()" } else { "0" });
            drop(r); let nueva = Pura { id: id.clone(), par, ret: ty }; if let Some((_, m)) = clave.split_once("::") { if veces[&format!("::{}", m.trim_end_matches("#d"))] == 1 { p.insert(format!("::{m}"), nueva.clone()); } } p.insert(clave, nueva);
        }
        if p.len() == antes { break }
    }
    (p, cod)
}
